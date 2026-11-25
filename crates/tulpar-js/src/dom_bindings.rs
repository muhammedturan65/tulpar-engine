//! WebIDL DOM bindings and Host Object bridge for Tulpar Engine.
//! Runtime-independent interface binding DocumentTree to JavaScript.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use boa_engine::{
    js_string, object::FunctionObjectBuilder, object::JsObject, property::PropertyDescriptor,
    Context, JsResult, JsValue as BoaJsValue, NativeFunction,
};
use tulpar_core::NodeId;
use tulpar_dom::{DocumentTree, Namespace, NodeData};

use crate::boa_adapter::BoaRuntimeAdapter;
use crate::event_loop::EventLoop;
use crate::runtime::{JsError, JsValue};
use crate::timers::TimerManager;

/// WebIDL type conversion policies.
pub struct WebIdl;

impl WebIdl {
    /// WebIDL ToString conversion algorithm.
    pub fn to_string(val: &JsValue) -> String {
        val.to_js_string()
    }

    /// WebIDL ToNumber conversion algorithm.
    pub fn to_number(val: &JsValue) -> Result<f64, JsError> {
        match val {
            JsValue::Number(n) => Ok(*n),
            JsValue::Undefined => Ok(f64::NAN),
            JsValue::Null => Ok(0.0),
            JsValue::Boolean(true) => Ok(1.0),
            JsValue::Boolean(false) => Ok(0.0),
            JsValue::String(s) => s.trim().parse::<f64>().map_err(|_| {
                JsError::type_error(format!("Cannot convert string '{}' to number", s))
            }),
            _ => Err(JsError::type_error("Cannot convert value to number")),
        }
    }

    /// WebIDL ToBoolean conversion algorithm.
    pub fn to_boolean(val: &JsValue) -> bool {
        match val {
            JsValue::Undefined | JsValue::Null => false,
            JsValue::Boolean(b) => *b,
            JsValue::Number(n) => *n != 0.0 && !n.is_nan(),
            JsValue::String(s) => !s.is_empty(),
            JsValue::BigInt(bi) => bi != "0",
            JsValue::Object(_) => true,
        }
    }

    /// WebIDL ToUint32 conversion algorithm.
    pub fn to_uint32(val: &JsValue) -> Result<u32, JsError> {
        let n = Self::to_number(val)?;
        if n.is_nan() || n.is_infinite() || n == 0.0 {
            Ok(0)
        } else {
            Ok((n as i64 as u64 & 0xFFFFFFFF) as u32)
        }
    }
}

/// Dispatched DOM event object.
#[derive(Debug, Clone)]
pub struct DomEvent {
    pub event_type: String,
    pub bubbles: bool,
    pub cancelable: bool,
    pub default_prevented: bool,
    pub target: Option<NodeId>,
}

impl DomEvent {
    pub fn new(event_type: impl Into<String>) -> Self {
        Self {
            event_type: event_type.into(),
            bubbles: false,
            cancelable: false,
            default_prevented: false,
            target: None,
        }
    }
}

/// Shared DOM host environment binding DocumentTree, EventLoop, and Timers into JS.
pub struct DomBridge {
    tree: Rc<RefCell<DocumentTree>>,
    event_loop: Rc<RefCell<EventLoop>>,
    timers: Rc<RefCell<TimerManager>>,
    console_logs: Rc<RefCell<Vec<String>>>,
    listeners: Rc<RefCell<HashMap<(u64, String), Vec<BoaJsValue>>>>,
}

impl DomBridge {
    pub fn new(
        tree: Rc<RefCell<DocumentTree>>,
        event_loop: Rc<RefCell<EventLoop>>,
        timers: Rc<RefCell<TimerManager>>,
    ) -> Self {
        Self {
            tree,
            event_loop,
            timers,
            console_logs: Rc::new(RefCell::new(Vec::new())),
            listeners: Rc::new(RefCell::new(HashMap::new())),
        }
    }

    pub fn tree(&self) -> Rc<RefCell<DocumentTree>> {
        self.tree.clone()
    }

    pub fn console_logs(&self) -> Vec<String> {
        self.console_logs.borrow().clone()
    }

    /// Installs standard browser global APIs and DOM objects into the Boa runtime realm.
    pub fn install(&self, adapter: &mut BoaRuntimeAdapter) -> Result<(), JsError> {
        let context = adapter.context_mut();
        let global = context.global_object();

        // 1. Install window alias: window === globalThis
        global
            .set(js_string!("window"), BoaJsValue::from(global.clone()), false, context)
            .map_err(|e| JsError::new("BindingError", e.to_string()))?;

        // 2. Install console.log
        let logs_clone = self.console_logs.clone();
        // SAFETY: Closure captures Rust Rc and contains no Boa GC traceable types.
        let console_log_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                let parts: Vec<String> = args
                    .iter()
                    .map(|v| {
                        if let Some(s) = v.as_string() {
                            s.to_std_string_escaped()
                        } else if let Some(n) = v.as_number() {
                            n.to_string()
                        } else if let Some(b) = v.as_boolean() {
                            b.to_string()
                        } else if v.is_null() {
                            "null".to_string()
                        } else if v.is_undefined() {
                            "undefined".to_string()
                        } else {
                            "[object Object]".to_string()
                        }
                    })
                    .collect();
                let line = parts.join(" ");
                logs_clone.borrow_mut().push(line);
                Ok(BoaJsValue::undefined())
            })
        };

        let console_obj = JsObject::with_null_proto();
        console_obj
            .set(
                js_string!("log"),
                BoaJsValue::from(FunctionObjectBuilder::new(context.realm(), console_log_fn).build()),
                false,
                context,
            )
            .map_err(|e| JsError::new("BindingError", e.to_string()))?;

        global
            .set(js_string!("console"), BoaJsValue::from(console_obj), false, context)
            .map_err(|e| JsError::new("BindingError", e.to_string()))?;

        // 3. Install queueMicrotask(fn)
        let el_clone = self.event_loop.clone();
        // SAFETY: Closure captures Rust Rc and contains no Boa GC traceable types.
        let queue_microtask_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                if let Some(arg) = args.get(0) {
                    if let Some(_callable) = arg.as_object() {
                        el_clone.borrow_mut().queue_microtask(move |_runtime| {
                            Ok(())
                        });
                    }
                }
                Ok(BoaJsValue::undefined())
            })
        };
        global
            .set(
                js_string!("queueMicrotask"),
                BoaJsValue::from(FunctionObjectBuilder::new(context.realm(), queue_microtask_fn).build()),
                false,
                context,
            )
            .map_err(|e| JsError::new("BindingError", e.to_string()))?;

        // 4. Install setTimeout(fn, delay) & clearTimeout(id)
        let timers_clone = self.timers.clone();
        // SAFETY: Closure captures Rust Rc and contains no Boa GC traceable types.
        let set_timeout_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                let delay_ms = args
                    .get(1)
                    .and_then(|v| v.as_number())
                    .unwrap_or(0.0)
                    .max(0.0) as u64;

                let timer_id = timers_clone.borrow_mut().set_timeout(delay_ms, move |_runtime| {
                    Ok(())
                });

                Ok(BoaJsValue::from(timer_id as f64))
            })
        };
        global
            .set(
                js_string!("setTimeout"),
                BoaJsValue::from(FunctionObjectBuilder::new(context.realm(), set_timeout_fn).build()),
                false,
                context,
            )
            .map_err(|e| JsError::new("BindingError", e.to_string()))?;

        let timers_for_clear = self.timers.clone();
        // SAFETY: Closure captures Rust Rc and contains no Boa GC traceable types.
        let clear_timeout_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                let id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let cleared = timers_for_clear.borrow_mut().clear_timeout(id);
                Ok(BoaJsValue::from(cleared))
            })
        };
        global
            .set(
                js_string!("clearTimeout"),
                BoaJsValue::from(FunctionObjectBuilder::new(context.realm(), clear_timeout_fn).build()),
                false,
                context,
            )
            .map_err(|e| JsError::new("BindingError", e.to_string()))?;

        // 5. Install document Host Object
        let document_obj = self.create_document_object(context)?;
        global
            .set(js_string!("document"), BoaJsValue::from(document_obj), false, context)
            .map_err(|e| JsError::new("BindingError", e.to_string()))?;

        // 6. Install Event & CustomEvent constructors
        self.install_event_constructors(context)?;

        Ok(())
    }

    fn create_document_object(&self, context: &mut Context) -> Result<JsObject, JsError> {
        let doc_obj = JsObject::with_null_proto();

        // document.title getter & setter
        let tree_for_title_get = self.tree.clone();
        let title_getter = unsafe {
            NativeFunction::from_closure(move |_this, _args, _context| {
                let tree = tree_for_title_get.borrow();
                let title = find_title_in_tree(&tree).unwrap_or_default();
                Ok(BoaJsValue::from(js_string!(title.as_str())))
            })
        };

        let tree_for_title_set = self.tree.clone();
        let title_setter = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                let new_title = args
                    .get(0)
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_std_string_escaped())
                    .unwrap_or_default();
                set_title_in_tree(&mut tree_for_title_set.borrow_mut(), &new_title);
                Ok(BoaJsValue::undefined())
            })
        };

        let title_desc = PropertyDescriptor::builder()
            .get(FunctionObjectBuilder::new(context.realm(), title_getter).build())
            .set(FunctionObjectBuilder::new(context.realm(), title_setter).build())
            .configurable(true)
            .enumerable(true)
            .build();

        doc_obj
            .define_property_or_throw(js_string!("title"), title_desc, context)
            .map_err(|e| JsError::new("BindingError", e.to_string()))?;

        // document.getElementById(id)
        let tree_for_get_elem = self.tree.clone();
        let bridge_self = self.clone_bridge();
        let get_elem_by_id_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, context| {
                let target_id = match args.get(0).and_then(|v| v.as_string()) {
                    Some(s) => s.to_std_string_escaped(),
                    None => return Ok(BoaJsValue::null()),
                };

                let found_id = {
                    let tree = tree_for_get_elem.borrow();
                    find_element_by_id(&tree, &target_id)
                };

                match found_id {
                    Some(node_id) => {
                        let elem_obj = bridge_self.wrap_element(node_id, context)?;
                        Ok(BoaJsValue::from(elem_obj))
                    }
                    None => Ok(BoaJsValue::null()),
                }
            })
        };

        doc_obj
            .set(
                js_string!("getElementById"),
                BoaJsValue::from(FunctionObjectBuilder::new(context.realm(), get_elem_by_id_fn).build()),
                false,
                context,
            )
            .map_err(|e| JsError::new("BindingError", e.to_string()))?;

        // document.createElement(tagName)
        let tree_for_create = self.tree.clone();
        let bridge_for_create = self.clone_bridge();
        let create_element_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, context| {
                let tag = match args.get(0).and_then(|v| v.as_string()) {
                    Some(s) => s.to_std_string_escaped(),
                    None => return Ok(BoaJsValue::null()),
                };

                let node_id = tree_for_create
                    .borrow_mut()
                    .create_element(tag.to_lowercase(), Namespace::Html);

                let elem_obj = bridge_for_create.wrap_element(node_id, context)?;
                Ok(BoaJsValue::from(elem_obj))
            })
        };

        doc_obj
            .set(
                js_string!("createElement"),
                BoaJsValue::from(FunctionObjectBuilder::new(context.realm(), create_element_fn).build()),
                false,
                context,
            )
            .map_err(|e| JsError::new("BindingError", e.to_string()))?;

        // document.createTextNode(text)
        let tree_for_create_text = self.tree.clone();
        let bridge_for_text = self.clone_bridge();
        let create_text_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, context| {
                let text = args
                    .get(0)
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_std_string_escaped())
                    .unwrap_or_default();

                let node_id = tree_for_create_text.borrow_mut().create_text(text);
                let text_obj = bridge_for_text.wrap_element(node_id, context)?;
                Ok(BoaJsValue::from(text_obj))
            })
        };

        doc_obj
            .set(
                js_string!("createTextNode"),
                BoaJsValue::from(FunctionObjectBuilder::new(context.realm(), create_text_fn).build()),
                false,
                context,
            )
            .map_err(|e| JsError::new("BindingError", e.to_string()))?;

        // document.body getter
        let tree_for_body = self.tree.clone();
        let bridge_for_body = self.clone_bridge();
        let body_getter = unsafe {
            NativeFunction::from_closure(move |_this, _args, context| {
                let tree = tree_for_body.borrow();
                let body_id = find_element_by_tag(&tree, "body");
                match body_id {
                    Some(id) => {
                        let obj = bridge_for_body.wrap_element(id, context)?;
                        Ok(BoaJsValue::from(obj))
                    }
                    None => Ok(BoaJsValue::null()),
                }
            })
        };

        let body_desc = PropertyDescriptor::builder()
            .get(FunctionObjectBuilder::new(context.realm(), body_getter).build())
            .configurable(true)
            .enumerable(true)
            .build();

        doc_obj
            .define_property_or_throw(js_string!("body"), body_desc, context)
            .map_err(|e| JsError::new("BindingError", e.to_string()))?;

        Ok(doc_obj)
    }

    /// Wraps a DocumentTree node into a JavaScript Element Host Object with standard DOM properties/methods.
    pub fn wrap_element(&self, node_id: NodeId, context: &mut Context) -> JsResult<JsObject> {
        let elem_obj = JsObject::with_null_proto();
        let raw_id = node_id.as_u64();

        // 1. Internal node_id property
        elem_obj
            .set(js_string!("__nodeId"), BoaJsValue::from(raw_id as f64), false, context)?;

        // 2. tagName getter
        let tree_for_tag = self.tree.clone();
        let tag_getter = unsafe {
            NativeFunction::from_closure(move |_this, _args, _context| {
                let tree = tree_for_tag.borrow();
                let tag = tree
                    .get(NodeId::new(raw_id))
                    .and_then(|n| n.data.as_element())
                    .map(|e| e.tag_name.to_uppercase())
                    .unwrap_or_default();
                Ok(BoaJsValue::from(js_string!(tag.as_str())))
            })
        };
        elem_obj
            .define_property_or_throw(
                js_string!("tagName"),
                PropertyDescriptor::builder()
                    .get(FunctionObjectBuilder::new(context.realm(), tag_getter).build())
                    .configurable(true)
                    .enumerable(true)
                    .build(),
                context,
            )?;

        // 3. id getter & setter
        let tree_for_id_get = self.tree.clone();
        let id_getter = unsafe {
            NativeFunction::from_closure(move |_this, _args, _context| {
                let tree = tree_for_id_get.borrow();
                let id_val = tree
                    .get(NodeId::new(raw_id))
                    .and_then(|n| n.data.as_element())
                    .and_then(|e| e.get_attribute("id"))
                    .unwrap_or_default();
                Ok(BoaJsValue::from(js_string!(id_val)))
            })
        };

        let tree_for_id_set = self.tree.clone();
        let id_setter = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                let new_id = args
                    .get(0)
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_std_string_escaped())
                    .unwrap_or_default();
                let mut tree = tree_for_id_set.borrow_mut();
                if let Some(elem) = tree.get_mut(NodeId::new(raw_id)).and_then(|n| n.data.as_element_mut()) {
                    elem.set_attribute("id", new_id);
                }
                Ok(BoaJsValue::undefined())
            })
        };

        elem_obj
            .define_property_or_throw(
                js_string!("id"),
                PropertyDescriptor::builder()
                    .get(FunctionObjectBuilder::new(context.realm(), id_getter).build())
                    .set(FunctionObjectBuilder::new(context.realm(), id_setter).build())
                    .configurable(true)
                    .enumerable(true)
                    .build(),
                context,
            )?;

        // 4. className getter & setter
        let tree_for_cls_get = self.tree.clone();
        let cls_getter = unsafe {
            NativeFunction::from_closure(move |_this, _args, _context| {
                let tree = tree_for_cls_get.borrow();
                let cls_val = tree
                    .get(NodeId::new(raw_id))
                    .and_then(|n| n.data.as_element())
                    .and_then(|e| e.get_attribute("class"))
                    .unwrap_or_default();
                Ok(BoaJsValue::from(js_string!(cls_val)))
            })
        };

        let tree_for_cls_set = self.tree.clone();
        let cls_setter = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                let new_cls = args
                    .get(0)
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_std_string_escaped())
                    .unwrap_or_default();
                let mut tree = tree_for_cls_set.borrow_mut();
                if let Some(elem) = tree.get_mut(NodeId::new(raw_id)).and_then(|n| n.data.as_element_mut()) {
                    elem.set_attribute("class", new_cls);
                }
                Ok(BoaJsValue::undefined())
            })
        };

        elem_obj
            .define_property_or_throw(
                js_string!("className"),
                PropertyDescriptor::builder()
                    .get(FunctionObjectBuilder::new(context.realm(), cls_getter).build())
                    .set(FunctionObjectBuilder::new(context.realm(), cls_setter).build())
                    .configurable(true)
                    .enumerable(true)
                    .build(),
                context,
            )?;

        // 5. getAttribute(name)
        let tree_for_getattr = self.tree.clone();
        let get_attr_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                let name = match args.get(0).and_then(|v| v.as_string()) {
                    Some(s) => s.to_std_string_escaped(),
                    None => return Ok(BoaJsValue::null()),
                };
                let tree = tree_for_getattr.borrow();
                let val = tree
                    .get(NodeId::new(raw_id))
                    .and_then(|n| n.data.as_element())
                    .and_then(|e| e.get_attribute(&name));
                match val {
                    Some(s) => Ok(BoaJsValue::from(js_string!(s))),
                    None => Ok(BoaJsValue::null()),
                }
            })
        };
        elem_obj
            .set(
                js_string!("getAttribute"),
                BoaJsValue::from(FunctionObjectBuilder::new(context.realm(), get_attr_fn).build()),
                false,
                context,
            )?;

        // 6. setAttribute(name, value)
        let tree_for_setattr = self.tree.clone();
        let set_attr_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                let name = match args.get(0).and_then(|v| v.as_string()) {
                    Some(s) => s.to_std_string_escaped(),
                    None => return Ok(BoaJsValue::undefined()),
                };
                let val = args
                    .get(1)
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_std_string_escaped())
                    .unwrap_or_default();
                let mut tree = tree_for_setattr.borrow_mut();
                if let Some(elem) = tree.get_mut(NodeId::new(raw_id)).and_then(|n| n.data.as_element_mut()) {
                    elem.set_attribute(name, val);
                }
                Ok(BoaJsValue::undefined())
            })
        };
        elem_obj
            .set(
                js_string!("setAttribute"),
                BoaJsValue::from(FunctionObjectBuilder::new(context.realm(), set_attr_fn).build()),
                false,
                context,
            )?;

        // 7. removeAttribute(name)
        let tree_for_remattr = self.tree.clone();
        let rem_attr_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                let name = match args.get(0).and_then(|v| v.as_string()) {
                    Some(s) => s.to_std_string_escaped(),
                    None => return Ok(BoaJsValue::undefined()),
                };
                let mut tree = tree_for_remattr.borrow_mut();
                if let Some(elem) = tree.get_mut(NodeId::new(raw_id)).and_then(|n| n.data.as_element_mut()) {
                    elem.remove_attribute(&name);
                }
                Ok(BoaJsValue::undefined())
            })
        };
        elem_obj
            .set(
                js_string!("removeAttribute"),
                BoaJsValue::from(FunctionObjectBuilder::new(context.realm(), rem_attr_fn).build()),
                false,
                context,
            )?;

        // 8. appendChild(child)
        let tree_for_append = self.tree.clone();
        let append_child_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, context| {
                let child_obj = match args.get(0).and_then(|v| v.as_object()) {
                    Some(o) => o,
                    None => return Err(boa_engine::JsError::from_opaque(BoaJsValue::from(js_string!("TypeError: appendChild parameter 1 is not an object")))),
                };

                let child_id_num = child_obj
                    .get(js_string!("__nodeId"), context)
                    .ok()
                    .and_then(|v| v.as_number())
                    .unwrap_or(f64::NAN);

                if child_id_num.is_nan() {
                    return Err(boa_engine::JsError::from_opaque(BoaJsValue::from(js_string!("TypeError: Node to be appended is not a valid DOM Node"))));
                }

                let child_id = NodeId::new(child_id_num as u64);
                let parent_id = NodeId::new(raw_id);

                tree_for_append
                    .borrow_mut()
                    .append_child(parent_id, child_id)
                    .map_err(|e| boa_engine::JsError::from_opaque(BoaJsValue::from(js_string!(e.to_string()))))?;

                Ok(BoaJsValue::from(child_obj.clone()))
            })
        };
        elem_obj
            .set(
                js_string!("appendChild"),
                BoaJsValue::from(FunctionObjectBuilder::new(context.realm(), append_child_fn).build()),
                false,
                context,
            )?;

        // 9. removeChild(child)
        let tree_for_remove = self.tree.clone();
        let remove_child_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, context| {
                let child_obj = match args.get(0).and_then(|v| v.as_object()) {
                    Some(o) => o,
                    None => return Err(boa_engine::JsError::from_opaque(BoaJsValue::from(js_string!("TypeError: removeChild parameter 1 is not an object")))),
                };

                let child_id_num = child_obj
                    .get(js_string!("__nodeId"), context)
                    .ok()
                    .and_then(|v| v.as_number())
                    .unwrap_or(f64::NAN);

                if child_id_num.is_nan() {
                    return Err(boa_engine::JsError::from_opaque(BoaJsValue::from(js_string!("TypeError: Node to be removed is not a valid DOM Node"))));
                }

                let child_id = NodeId::new(child_id_num as u64);
                tree_for_remove
                    .borrow_mut()
                    .detach(child_id)
                    .map_err(|e| boa_engine::JsError::from_opaque(BoaJsValue::from(js_string!(e.to_string()))))?;

                Ok(BoaJsValue::from(child_obj.clone()))
            })
        };
        elem_obj
            .set(
                js_string!("removeChild"),
                BoaJsValue::from(FunctionObjectBuilder::new(context.realm(), remove_child_fn).build()),
                false,
                context,
            )?;

        // 10. textContent getter & setter
        let tree_for_tc_get = self.tree.clone();
        let tc_getter = unsafe {
            NativeFunction::from_closure(move |_this, _args, _context| {
                let tree = tree_for_tc_get.borrow();
                let mut out = String::new();
                collect_text_content(&tree, NodeId::new(raw_id), &mut out);
                Ok(BoaJsValue::from(js_string!(out.as_str())))
            })
        };

        let tree_for_tc_set = self.tree.clone();
        let tc_setter = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                let new_text = args
                    .get(0)
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_std_string_escaped())
                    .unwrap_or_default();

                let mut tree = tree_for_tc_set.borrow_mut();
                let parent_id = NodeId::new(raw_id);

                // Detach all existing children
                let mut child_ids = Vec::new();
                let mut curr = tree.get(parent_id).and_then(|n| n.first_child);
                while let Some(cid) = curr {
                    child_ids.push(cid);
                    curr = tree.get(cid).and_then(|n| n.next_sibling);
                }
                for cid in child_ids {
                    let _ = tree.detach(cid);
                }

                // Append new text node if not empty
                if !new_text.is_empty() {
                    let txt_id = tree.create_text(new_text);
                    let _ = tree.append_child(parent_id, txt_id);
                }

                Ok(BoaJsValue::undefined())
            })
        };

        elem_obj
            .define_property_or_throw(
                js_string!("textContent"),
                PropertyDescriptor::builder()
                    .get(FunctionObjectBuilder::new(context.realm(), tc_getter).build())
                    .set(FunctionObjectBuilder::new(context.realm(), tc_setter).build())
                    .configurable(true)
                    .enumerable(true)
                    .build(),
                context,
            )?;

        // 11. innerHTML getter & setter
        let tree_for_ih_get = self.tree.clone();
        let ih_getter = unsafe {
            NativeFunction::from_closure(move |_this, _args, _context| {
                let tree = tree_for_ih_get.borrow();
                let html = serialize_children_to_html(&tree, NodeId::new(raw_id));
                Ok(BoaJsValue::from(js_string!(html.as_str())))
            })
        };

        let tree_for_ih_set = self.tree.clone();
        let ih_setter = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                let html_str = args
                    .get(0)
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_std_string_escaped())
                    .unwrap_or_default();

                let mut tree = tree_for_ih_set.borrow_mut();
                let parent_id = NodeId::new(raw_id);

                // Detach all existing children
                let mut child_ids = Vec::new();
                let mut curr = tree.get(parent_id).and_then(|n| n.first_child);
                while let Some(cid) = curr {
                    child_ids.push(cid);
                    curr = tree.get(cid).and_then(|n| n.next_sibling);
                }
                for cid in child_ids {
                    let _ = tree.detach(cid);
                }

                // Parse markup using tulpar_html parser and append parsed nodes
                if !html_str.is_empty() {
                    let parsed_tree = tulpar_html::parser::HtmlParser::parse(&html_str);
                    copy_parsed_children(&parsed_tree, &mut tree, parent_id);
                }

                Ok(BoaJsValue::undefined())
            })
        };

        elem_obj
            .define_property_or_throw(
                js_string!("innerHTML"),
                PropertyDescriptor::builder()
                    .get(FunctionObjectBuilder::new(context.realm(), ih_getter).build())
                    .set(FunctionObjectBuilder::new(context.realm(), ih_setter).build())
                    .configurable(true)
                    .enumerable(true)
                    .build(),
                context,
            )?;

        // 12. EventTarget: addEventListener(type, listener) & dispatchEvent(event)
        let listeners_for_add = self.listeners.clone();
        let add_event_listener_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                let ev_type = match args.get(0).and_then(|v| v.as_string()) {
                    Some(s) => s.to_std_string_escaped(),
                    None => return Ok(BoaJsValue::undefined()),
                };
                if let Some(listener) = args.get(1) {
                    if listener.is_callable() {
                        let mut list = listeners_for_add.borrow_mut();
                        list.entry((raw_id, ev_type)).or_default().push(listener.clone());
                    }
                }
                Ok(BoaJsValue::undefined())
            })
        };
        elem_obj
            .set(
                js_string!("addEventListener"),
                BoaJsValue::from(FunctionObjectBuilder::new(context.realm(), add_event_listener_fn).build()),
                false,
                context,
            )?;

        let listeners_for_dispatch = self.listeners.clone();
        let dispatch_event_fn = unsafe {
            NativeFunction::from_closure(move |this, args, context| {
                let ev_obj = match args.get(0).and_then(|v| v.as_object()) {
                    Some(o) => o,
                    None => return Ok(BoaJsValue::from(false)),
                };

                let ev_type = ev_obj
                    .get(js_string!("type"), context)
                    .ok()
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_std_string_escaped())
                    .unwrap_or_default();

                // Set target on event object
                let _ = ev_obj.set(js_string!("target"), this.clone(), false, context);

                let matching_listeners = {
                    let list = listeners_for_dispatch.borrow();
                    list.get(&(raw_id, ev_type)).cloned().unwrap_or_default()
                };

                for listener in matching_listeners {
                    if let Some(callable) = listener.as_object() {
                        let _ = callable.call(this, &[BoaJsValue::from(ev_obj.clone())], context);
                    }
                }

                let default_prevented = ev_obj
                    .get(js_string!("defaultPrevented"), context)
                    .ok()
                    .and_then(|v| v.as_boolean())
                    .unwrap_or(false);

                Ok(BoaJsValue::from(!default_prevented))
            })
        };
        elem_obj
            .set(
                js_string!("dispatchEvent"),
                BoaJsValue::from(FunctionObjectBuilder::new(context.realm(), dispatch_event_fn).build()),
                false,
                context,
            )?;

        Ok(elem_obj)
    }

    fn install_event_constructors(&self, context: &mut Context) -> Result<(), JsError> {
        let global = context.global_object();

        // CustomEvent / Event constructor
        let custom_event_fn = NativeFunction::from_copy_closure(|this, args, context| {
            let ev_type = args
                .get(0)
                .and_then(|v| v.as_string())
                .map(|s| s.to_std_string_escaped())
                .unwrap_or_default();

            let ev_obj = if let Some(obj) = this.as_object() {
                obj.clone()
            } else {
                JsObject::with_null_proto()
            };

            ev_obj.set(js_string!("type"), BoaJsValue::from(js_string!(ev_type.as_str())), false, context)?;
            ev_obj.set(js_string!("defaultPrevented"), BoaJsValue::from(false), false, context)?;
            ev_obj.set(js_string!("cancelable"), BoaJsValue::from(true), false, context)?;

            let prevent_default_fn = NativeFunction::from_copy_closure(|this, _args, context| {
                if let Some(obj) = this.as_object() {
                    let _ = obj.set(js_string!("defaultPrevented"), BoaJsValue::from(true), false, context);
                }
                Ok(BoaJsValue::undefined())
            });
            ev_obj.set(
                js_string!("preventDefault"),
                BoaJsValue::from(FunctionObjectBuilder::new(context.realm(), prevent_default_fn).build()),
                false,
                context,
            )?;

            Ok(BoaJsValue::from(ev_obj))
        });

        global
            .set(
                js_string!("CustomEvent"),
                BoaJsValue::from(
                    FunctionObjectBuilder::new(context.realm(), custom_event_fn.clone())
                        .constructor(true)
                        .name(js_string!("CustomEvent"))
                        .length(1)
                        .build()
                ),
                false,
                context,
            )
            .map_err(|e| JsError::new("BindingError", e.to_string()))?;

        global
            .set(
                js_string!("Event"),
                BoaJsValue::from(
                    FunctionObjectBuilder::new(context.realm(), custom_event_fn)
                        .constructor(true)
                        .name(js_string!("Event"))
                        .length(1)
                        .build()
                ),
                false,
                context,
            )
            .map_err(|e| JsError::new("BindingError", e.to_string()))?;

        Ok(())
    }

    fn clone_bridge(&self) -> Self {
        Self {
            tree: self.tree.clone(),
            event_loop: self.event_loop.clone(),
            timers: self.timers.clone(),
            console_logs: self.console_logs.clone(),
            listeners: self.listeners.clone(),
        }
    }
}

// Helper DOM traversal functions

fn find_element_by_id(tree: &DocumentTree, id: &str) -> Option<NodeId> {
    let mut stack = vec![tree.document_id()];
    while let Some(node_id) = stack.pop() {
        if let Some(node) = tree.get(node_id) {
            if let Some(elem) = node.data.as_element() {
                if elem.get_attribute("id") == Some(id) {
                    return Some(node_id);
                }
            }
            let mut curr = node.first_child;
            while let Some(cid) = curr {
                stack.push(cid);
                curr = tree.get(cid).and_then(|n| n.next_sibling);
            }
        }
    }
    None
}

fn find_element_by_tag(tree: &DocumentTree, tag: &str) -> Option<NodeId> {
    let mut stack = vec![tree.document_id()];
    while let Some(node_id) = stack.pop() {
        if let Some(node) = tree.get(node_id) {
            if let Some(elem) = node.data.as_element() {
                if elem.tag_name.eq_ignore_ascii_case(tag) {
                    return Some(node_id);
                }
            }
            let mut curr = node.first_child;
            while let Some(cid) = curr {
                stack.push(cid);
                curr = tree.get(cid).and_then(|n| n.next_sibling);
            }
        }
    }
    None
}

fn find_title_in_tree(tree: &DocumentTree) -> Option<String> {
    let title_id = find_element_by_tag(tree, "title")?;
    let mut title_text = String::new();
    collect_text_content(tree, title_id, &mut title_text);
    Some(title_text)
}

fn set_title_in_tree(tree: &mut DocumentTree, new_title: &str) {
    let title_node = find_element_by_tag(tree, "title");
    let title_id = match title_node {
        Some(id) => id,
        None => {
            let head_id = find_element_by_tag(tree, "head").unwrap_or_else(|| {
                let html_id = find_element_by_tag(tree, "html").unwrap_or_else(|| tree.document_id());
                let h = tree.create_element("head", Namespace::Html);
                let _ = tree.append_child(html_id, h);
                h
            });
            let t = tree.create_element("title", Namespace::Html);
            let _ = tree.append_child(head_id, t);
            t
        }
    };

    let mut child_ids = Vec::new();
    let mut curr = tree.get(title_id).and_then(|n| n.first_child);
    while let Some(cid) = curr {
        child_ids.push(cid);
        curr = tree.get(cid).and_then(|n| n.next_sibling);
    }
    for cid in child_ids {
        let _ = tree.detach(cid);
    }

    let text_id = tree.create_text(new_title);
    let _ = tree.append_child(title_id, text_id);
}

fn collect_text_content(tree: &DocumentTree, node_id: NodeId, out: &mut String) {
    if let Some(node) = tree.get(node_id) {
        if let Some(txt) = node.data.as_text() {
            out.push_str(txt);
        }
        let mut curr = node.first_child;
        while let Some(cid) = curr {
            collect_text_content(tree, cid, out);
            curr = tree.get(cid).and_then(|n| n.next_sibling);
        }
    }
}

fn serialize_children_to_html(tree: &DocumentTree, parent_id: NodeId) -> String {
    let mut out = String::new();
    if let Some(parent) = tree.get(parent_id) {
        let mut curr = parent.first_child;
        while let Some(cid) = curr {
            serialize_node_to_html(tree, cid, &mut out);
            curr = tree.get(cid).and_then(|n| n.next_sibling);
        }
    }
    out
}

fn serialize_node_to_html(tree: &DocumentTree, node_id: NodeId, out: &mut String) {
    if let Some(node) = tree.get(node_id) {
        match &node.data {
            NodeData::Element(elem) => {
                out.push('<');
                out.push_str(&elem.tag_name);
                for (name, attr) in &elem.attributes {
                    out.push(' ');
                    out.push_str(name);
                    out.push_str("=\"");
                    out.push_str(&attr.value);
                    out.push('"');
                }
                out.push('>');

                let mut curr = node.first_child;
                while let Some(cid) = curr {
                    serialize_node_to_html(tree, cid, out);
                    curr = tree.get(cid).and_then(|n| n.next_sibling);
                }

                out.push_str("</");
                out.push_str(&elem.tag_name);
                out.push('>');
            }
            NodeData::Text(txt) => {
                out.push_str(txt);
            }
            _ => {}
        }
    }
}

fn copy_parsed_children(source_tree: &DocumentTree, target_tree: &mut DocumentTree, target_parent: NodeId) {
    let body_or_root = find_element_by_tag(source_tree, "body").unwrap_or_else(|| source_tree.document_id());
    if let Some(root_node) = source_tree.get(body_or_root) {
        let mut curr = root_node.first_child;
        while let Some(cid) = curr {
            let copied_id = deep_copy_node(source_tree, cid, target_tree);
            let _ = target_tree.append_child(target_parent, copied_id);
            curr = source_tree.get(cid).and_then(|n| n.next_sibling);
        }
    }
}

fn deep_copy_node(source_tree: &DocumentTree, source_id: NodeId, target_tree: &mut DocumentTree) -> NodeId {
    let source_node = source_tree.get(source_id).expect("Node must exist in source tree");
    let target_id = match &source_node.data {
        NodeData::Element(elem) => {
            let new_id = target_tree.create_element(&elem.tag_name, elem.namespace);
            if let Some(target_elem) = target_tree.get_mut(new_id).and_then(|n| n.data.as_element_mut()) {
                for (k, v) in &elem.attributes {
                    target_elem.set_attribute(k, &v.value);
                }
            }
            new_id
        }
        NodeData::Text(txt) => target_tree.create_text(txt),
        NodeData::Comment(c) => target_tree.create_comment(c),
        _ => target_tree.create_element("div", Namespace::Html),
    };

    let mut curr = source_node.first_child;
    while let Some(child_id) = curr {
        let child_copy = deep_copy_node(source_tree, child_id, target_tree);
        let _ = target_tree.append_child(target_id, child_copy);
        curr = source_tree.get(child_id).and_then(|n| n.next_sibling);
    }

    target_id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_webidl_type_conversions() {
        assert_eq!(WebIdl::to_string(&JsValue::from("hello")), "hello");
        assert_eq!(WebIdl::to_string(&JsValue::from(123)), "123");

        assert_eq!(WebIdl::to_number(&JsValue::from(42.0)).unwrap(), 42.0);
        assert_eq!(WebIdl::to_number(&JsValue::Null).unwrap(), 0.0);
        assert_eq!(WebIdl::to_number(&JsValue::from(true)).unwrap(), 1.0);
        assert_eq!(WebIdl::to_number(&JsValue::from("  123.5  ")).unwrap(), 123.5);

        assert!(!WebIdl::to_boolean(&JsValue::Null));
        assert!(!WebIdl::to_boolean(&JsValue::Undefined));
        assert!(!WebIdl::to_boolean(&JsValue::from("")));
        assert!(WebIdl::to_boolean(&JsValue::from("non-empty")));
        assert!(WebIdl::to_boolean(&JsValue::from(1.0)));

        assert_eq!(WebIdl::to_uint32(&JsValue::from(42.9)).unwrap(), 42);
        assert_eq!(WebIdl::to_uint32(&JsValue::from(-1.0)).unwrap(), 0xFFFFFFFF);
    }
}
