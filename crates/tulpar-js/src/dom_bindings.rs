//! WebIDL DOM bindings and Host Object bridge for Tulpar Engine.
//! Runtime-independent interface binding DocumentTree to JavaScript per ADR-0002.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use tulpar_core::NodeId;
use tulpar_dom::{DocumentTree, Namespace, NodeData};
use tulpar_net::{CredentialsMode, FetchEngine, FetchRequest, RequestMode, TulparUrl};
use tulpar_security::{PermissionDescriptor, PermissionManager, PermissionType};
use tulpar_storage::{StorageEngine, StoragePartitionKey};

use crate::event_loop::{EventLoop, TaskQueueHandle};
use crate::runtime::{JsError, JsRuntime, JsValue};
use crate::timers::TimerManager;

/// WebIDL type conversion policies conforming to WebIDL / ECMAScript specs.
pub struct WebIdl;

impl WebIdl {
    /// WebIDL ToString conversion algorithm.
    pub fn to_string(val: &JsValue) -> String {
        val.to_js_string()
    }

    /// WebIDL ToNumber conversion algorithm.
    /// Non-numeric string parsing returns NaN, NEVER throwing a TypeError.
    pub fn to_number(val: &JsValue) -> Result<f64, JsError> {
        match val {
            JsValue::Number(n) => Ok(*n),
            JsValue::Undefined => Ok(f64::NAN),
            JsValue::Null => Ok(0.0),
            JsValue::Boolean(true) => Ok(1.0),
            JsValue::Boolean(false) => Ok(0.0),
            JsValue::String(s) => {
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    Ok(0.0)
                } else {
                    Ok(trimmed.parse::<f64>().unwrap_or(f64::NAN))
                }
            }
            JsValue::BigInt(bi) => Ok(bi.parse::<f64>().unwrap_or(f64::NAN)),
            JsValue::Object(_) => Ok(f64::NAN),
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
            cancelable: true,
            default_prevented: false,
            target: None,
        }
    }
}

/// Shared DOM host environment binding DocumentTree, EventLoop, and Timers into JS.
/// Completely decoupled from concrete JS engines (ADR-0002).
pub struct DomBridge {
    tree: Rc<RefCell<DocumentTree>>,
    queue_handle: TaskQueueHandle,
    timers: Rc<RefCell<TimerManager>>,
    console_logs: Rc<RefCell<Vec<String>>>,
    listeners: Rc<RefCell<HashMap<(u64, String), Vec<u64>>>>,
    fetch_engine: Arc<FetchEngine>,
    document_url: Rc<RefCell<TulparUrl>>,
    storage_engine: Arc<StorageEngine>,
    permission_manager: Arc<Mutex<PermissionManager>>,
    session_id: String,
}

impl DomBridge {
    pub fn new(
        tree: Rc<RefCell<DocumentTree>>,
        event_loop: Rc<RefCell<EventLoop>>,
        timers: Rc<RefCell<TimerManager>>,
    ) -> Self {
        let queue_handle = event_loop.borrow().queue_handle();
        let session_id = format!(
            "session_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        Self {
            tree,
            queue_handle,
            timers,
            console_logs: Rc::new(RefCell::new(Vec::new())),
            listeners: Rc::new(RefCell::new(HashMap::new())),
            fetch_engine: Arc::new(FetchEngine::new()),
            document_url: Rc::new(RefCell::new(
                TulparUrl::parse("https://tulpar.local/").unwrap(),
            )),
            storage_engine: Arc::new(StorageEngine::in_memory().unwrap()),
            permission_manager: Arc::new(Mutex::new(PermissionManager::new())),
            session_id,
        }
    }

    pub fn with_fetch_engine(
        tree: Rc<RefCell<DocumentTree>>,
        event_loop: Rc<RefCell<EventLoop>>,
        timers: Rc<RefCell<TimerManager>>,
        fetch_engine: Arc<FetchEngine>,
    ) -> Self {
        let queue_handle = event_loop.borrow().queue_handle();
        let session_id = format!(
            "session_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        Self {
            tree,
            queue_handle,
            timers,
            console_logs: Rc::new(RefCell::new(Vec::new())),
            listeners: Rc::new(RefCell::new(HashMap::new())),
            fetch_engine,
            document_url: Rc::new(RefCell::new(
                TulparUrl::parse("https://tulpar.local/").unwrap(),
            )),
            storage_engine: Arc::new(StorageEngine::in_memory().unwrap()),
            permission_manager: Arc::new(Mutex::new(PermissionManager::new())),
            session_id,
        }
    }

    pub fn with_permission_manager(
        mut self,
        permission_manager: Arc<Mutex<PermissionManager>>,
    ) -> Self {
        self.permission_manager = permission_manager;
        self
    }

    pub fn permission_manager(&self) -> Arc<Mutex<PermissionManager>> {
        self.permission_manager.clone()
    }

    pub fn with_session_id(mut self, session_id: impl Into<String>) -> Self {
        self.session_id = session_id.into();
        self
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    pub fn with_storage_engine(mut self, storage_engine: Arc<StorageEngine>) -> Self {
        self.storage_engine = storage_engine;
        self
    }

    pub fn storage_engine(&self) -> Arc<StorageEngine> {
        self.storage_engine.clone()
    }

    pub fn document_url(&self) -> TulparUrl {
        self.document_url.borrow().clone()
    }

    pub fn set_document_url(&self, url: TulparUrl) {
        *self.document_url.borrow_mut() = url;
    }

    pub fn tree(&self) -> Rc<RefCell<DocumentTree>> {
        self.tree.clone()
    }

    pub fn console_logs(&self) -> Vec<String> {
        self.console_logs.borrow().clone()
    }

    /// Installs standard browser global APIs and DOM objects into the runtime realm.
    /// Strictly operates on `&mut dyn JsRuntime` per ADR-0002 engine isolation.
    pub fn install(&self, runtime: &mut dyn JsRuntime) -> Result<(), JsError> {
        // 1. Install console.log host function
        let logs_clone = self.console_logs.clone();
        runtime.register_global_function(
            "__tulpar_console_log",
            Box::new(move |args| {
                let parts: Vec<String> = args.iter().map(|v| v.to_js_string()).collect();
                let line = parts.join(" ");
                logs_clone.borrow_mut().push(line);
                Ok(JsValue::Undefined)
            }),
        )?;

        // 2. Install queueMicrotask host function using decoupled TaskQueueHandle (no reentrancy panic)
        let q_clone = self.queue_handle.clone();
        runtime.register_global_function(
            "__tulpar_queue_microtask",
            Box::new(move |args| {
                if let Some(JsValue::Object(func_handle)) = args.get(0) {
                    let handle = *func_handle;
                    q_clone.queue_microtask(move |rt| {
                        rt.call_function(handle, None, &[])?;
                        Ok(())
                    });
                }
                Ok(JsValue::Undefined)
            }),
        )?;

        // 3. Install setTimeout & clearTimeout host functions
        let timers_timeout = self.timers.clone();
        runtime.register_global_function(
            "__tulpar_set_timeout",
            Box::new(move |args| {
                let func_handle = match args.get(0) {
                    Some(JsValue::Object(h)) => *h,
                    _ => return Ok(JsValue::Number(0.0)),
                };

                let delay_ms = match args.get(1) {
                    Some(v) => WebIdl::to_number(v).unwrap_or(0.0).max(0.0) as u64,
                    None => 0,
                };

                let timer_id = timers_timeout
                    .borrow_mut()
                    .set_timeout(delay_ms, move |rt| {
                        rt.call_function(func_handle, None, &[])?;
                        Ok(())
                    });

                Ok(JsValue::Number(timer_id as f64))
            }),
        )?;

        let timers_clear = self.timers.clone();
        runtime.register_global_function(
            "__tulpar_clear_timeout",
            Box::new(move |args| {
                let id = match args.get(0) {
                    Some(v) => WebIdl::to_number(v).unwrap_or(0.0) as u64,
                    None => 0,
                };
                let cleared = timers_clear.borrow_mut().clear_timeout(id);
                Ok(JsValue::Boolean(cleared))
            }),
        )?;

        // 4. Install document host functions
        let tree_title_get = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_doc_get_title",
            Box::new(move |_args| {
                let tree = tree_title_get.borrow();
                let title = find_title_in_tree(&tree).unwrap_or_default();
                Ok(JsValue::String(title))
            }),
        )?;

        let tree_title_set = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_doc_set_title",
            Box::new(move |args| {
                let new_title = match args.get(0) {
                    Some(v) => WebIdl::to_string(v),
                    None => String::new(),
                };
                set_title_in_tree(&mut tree_title_set.borrow_mut(), &new_title);
                Ok(JsValue::Undefined)
            }),
        )?;

        let tree_get_elem = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_doc_get_element_by_id",
            Box::new(move |args| {
                let id = match args.get(0) {
                    Some(v) => WebIdl::to_string(v),
                    None => return Ok(JsValue::Null),
                };
                let tree = tree_get_elem.borrow();
                match find_element_by_id(&tree, &id) {
                    Some(nid) => Ok(JsValue::Number(nid.as_u64() as f64)),
                    None => Ok(JsValue::Null),
                }
            }),
        )?;

        let tree_create_elem = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_doc_create_element",
            Box::new(move |args| {
                let tag = match args.get(0) {
                    Some(v) => WebIdl::to_string(v).to_lowercase(),
                    None => "div".to_string(),
                };
                let nid = tree_create_elem
                    .borrow_mut()
                    .create_element(tag, Namespace::Html);
                Ok(JsValue::Number(nid.as_u64() as f64))
            }),
        )?;

        let tree_create_text = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_doc_create_text_node",
            Box::new(move |args| {
                let text = match args.get(0) {
                    Some(v) => WebIdl::to_string(v),
                    None => String::new(),
                };
                let nid = tree_create_text.borrow_mut().create_text(text);
                Ok(JsValue::Number(nid.as_u64() as f64))
            }),
        )?;

        let tree_body = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_doc_get_body",
            Box::new(move |_args| {
                let tree = tree_body.borrow();
                match find_element_by_tag(&tree, "body") {
                    Some(nid) => Ok(JsValue::Number(nid.as_u64() as f64)),
                    None => Ok(JsValue::Null),
                }
            }),
        )?;

        let tree_head = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_doc_get_head",
            Box::new(move |_args| {
                let tree = tree_head.borrow();
                match find_element_by_tag(&tree, "head") {
                    Some(nid) => Ok(JsValue::Number(nid.as_u64() as f64)),
                    None => Ok(JsValue::Null),
                }
            }),
        )?;

        let tree_doc_elem = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_doc_get_document_element",
            Box::new(move |_args| {
                let tree = tree_doc_elem.borrow();
                match find_element_by_tag(&tree, "html") {
                    Some(nid) => Ok(JsValue::Number(nid.as_u64() as f64)),
                    None => Ok(JsValue::Null),
                }
            }),
        )?;

        let tree_qs = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_doc_query_selector",
            Box::new(move |args| {
                let sel = match args.get(0) {
                    Some(v) => WebIdl::to_string(v),
                    None => return Ok(JsValue::Null),
                };
                let tree = tree_qs.borrow();
                match query_selector_single(&tree, tree.document_id(), &sel) {
                    Some(nid) => Ok(JsValue::Number(nid.as_u64() as f64)),
                    None => Ok(JsValue::Null),
                }
            }),
        )?;

        // 5. Install element host functions
        let tree_tag = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_get_tag",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let tree = tree_tag.borrow();
                let tag = tree
                    .get(NodeId::new(raw_id))
                    .and_then(|n| n.data.as_element())
                    .map(|e| e.tag_name.to_uppercase())
                    .unwrap_or_default();
                Ok(JsValue::String(tag))
            }),
        )?;

        let tree_id_get = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_get_id",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let tree = tree_id_get.borrow();
                let id_val = tree
                    .get(NodeId::new(raw_id))
                    .and_then(|n| n.data.as_element())
                    .and_then(|e| e.get_attribute("id"))
                    .unwrap_or_default();
                Ok(JsValue::String(id_val.to_string()))
            }),
        )?;

        let tree_id_set = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_set_id",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let new_id = args.get(1).map(WebIdl::to_string).unwrap_or_default();
                let mut tree = tree_id_set.borrow_mut();
                if let Some(elem) = tree
                    .get_mut(NodeId::new(raw_id))
                    .and_then(|n| n.data.as_element_mut())
                {
                    elem.set_attribute("id", new_id);
                }
                Ok(JsValue::Undefined)
            }),
        )?;

        let tree_cls_get = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_get_class",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let tree = tree_cls_get.borrow();
                let cls_val = tree
                    .get(NodeId::new(raw_id))
                    .and_then(|n| n.data.as_element())
                    .and_then(|e| e.get_attribute("class"))
                    .unwrap_or_default();
                Ok(JsValue::String(cls_val.to_string()))
            }),
        )?;

        let tree_cls_set = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_set_class",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let new_cls = args.get(1).map(WebIdl::to_string).unwrap_or_default();
                let mut tree = tree_cls_set.borrow_mut();
                if let Some(elem) = tree
                    .get_mut(NodeId::new(raw_id))
                    .and_then(|n| n.data.as_element_mut())
                {
                    elem.set_attribute("class", new_cls);
                }
                Ok(JsValue::Undefined)
            }),
        )?;

        let tree_getattr = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_get_attr",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let name = match args.get(1) {
                    Some(v) => WebIdl::to_string(v),
                    None => return Ok(JsValue::Null),
                };
                let tree = tree_getattr.borrow();
                let val = tree
                    .get(NodeId::new(raw_id))
                    .and_then(|n| n.data.as_element())
                    .and_then(|e| e.get_attribute(&name));
                match val {
                    Some(s) => Ok(JsValue::String(s.to_string())),
                    None => Ok(JsValue::Null),
                }
            }),
        )?;

        let tree_setattr = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_set_attr",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let name = match args.get(1) {
                    Some(v) => WebIdl::to_string(v),
                    None => return Ok(JsValue::Undefined),
                };
                let val = match args.get(2) {
                    Some(v) => WebIdl::to_string(v),
                    None => String::new(),
                };
                let mut tree = tree_setattr.borrow_mut();
                if let Some(elem) = tree
                    .get_mut(NodeId::new(raw_id))
                    .and_then(|n| n.data.as_element_mut())
                {
                    elem.set_attribute(name, val);
                }
                Ok(JsValue::Undefined)
            }),
        )?;

        let tree_remattr = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_rem_attr",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let name = match args.get(1) {
                    Some(v) => WebIdl::to_string(v),
                    None => return Ok(JsValue::Undefined),
                };
                let mut tree = tree_remattr.borrow_mut();
                if let Some(elem) = tree
                    .get_mut(NodeId::new(raw_id))
                    .and_then(|n| n.data.as_element_mut())
                {
                    elem.remove_attribute(&name);
                }
                Ok(JsValue::Undefined)
            }),
        )?;

        let tree_hasattr = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_has_attr",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let name = match args.get(1) {
                    Some(v) => WebIdl::to_string(v),
                    None => return Ok(JsValue::Boolean(false)),
                };
                let tree = tree_hasattr.borrow();
                let has = tree
                    .get(NodeId::new(raw_id))
                    .and_then(|n| n.data.as_element())
                    .map(|e| e.get_attribute(&name).is_some())
                    .unwrap_or(false);
                Ok(JsValue::Boolean(has))
            }),
        )?;

        let tree_append = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_append_child",
            Box::new(move |args| {
                let raw_parent = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let raw_child = args.get(1).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let parent_id = NodeId::new(raw_parent);
                let child_id = NodeId::new(raw_child);

                tree_append
                    .borrow_mut()
                    .append_child(parent_id, child_id)
                    .map_err(|e| JsError::new("HierarchyRequestError", e.to_string()))?;

                Ok(JsValue::Undefined)
            }),
        )?;

        // removeChild returning status message for clean WebIDL exception mapping
        let tree_remove = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_remove_child",
            Box::new(move |args| {
                let raw_parent = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let raw_child = args.get(1).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let parent_id = NodeId::new(raw_parent);
                let child_id = NodeId::new(raw_child);

                let current_parent = tree_remove.borrow().get(child_id).and_then(|n| n.parent);
                if current_parent != Some(parent_id) {
                    return Ok(JsValue::String(
                        "NotFoundError: The node to be removed is not a child of this node."
                            .to_string(),
                    ));
                }

                if let Err(e) = tree_remove.borrow_mut().detach(child_id) {
                    return Ok(JsValue::String(format!("DOMException: {}", e)));
                }

                Ok(JsValue::Null)
            }),
        )?;

        let tree_tc_get = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_get_tc",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let tree = tree_tc_get.borrow();
                let mut out = String::new();
                collect_text_content(&tree, NodeId::new(raw_id), &mut out);
                Ok(JsValue::String(out))
            }),
        )?;

        let tree_tc_set = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_set_tc",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let new_text = args.get(1).map(WebIdl::to_string).unwrap_or_default();
                let mut tree = tree_tc_set.borrow_mut();
                let parent_id = NodeId::new(raw_id);

                let mut child_ids = Vec::new();
                let mut curr = tree.get(parent_id).and_then(|n| n.first_child);
                while let Some(cid) = curr {
                    child_ids.push(cid);
                    curr = tree.get(cid).and_then(|n| n.next_sibling);
                }
                for cid in child_ids {
                    let _ = tree.detach(cid);
                }

                if !new_text.is_empty() {
                    let txt_id = tree.create_text(new_text);
                    let _ = tree.append_child(parent_id, txt_id);
                }

                Ok(JsValue::Undefined)
            }),
        )?;

        let tree_ih_get = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_get_ih",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let tree = tree_ih_get.borrow();
                let html = serialize_children_to_html(&tree, NodeId::new(raw_id));
                Ok(JsValue::String(html))
            }),
        )?;

        let tree_ih_set = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_set_ih",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let html_str = args.get(1).map(WebIdl::to_string).unwrap_or_default();
                let mut tree = tree_ih_set.borrow_mut();
                let parent_id = NodeId::new(raw_id);

                let mut child_ids = Vec::new();
                let mut curr = tree.get(parent_id).and_then(|n| n.first_child);
                while let Some(cid) = curr {
                    child_ids.push(cid);
                    curr = tree.get(cid).and_then(|n| n.next_sibling);
                }
                for cid in child_ids {
                    let _ = tree.detach(cid);
                }

                if !html_str.is_empty() {
                    let parsed_tree = tulpar_html::parser::HtmlParser::parse(&html_str);
                    copy_parsed_children(&parsed_tree, &mut tree, parent_id);
                }

                Ok(JsValue::Undefined)
            }),
        )?;

        let tree_parent = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_get_parent",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let tree = tree_parent.borrow();
                match tree.get(NodeId::new(raw_id)).and_then(|n| n.parent) {
                    Some(pid) if pid != tree.document_id() => {
                        Ok(JsValue::Number(pid.as_u64() as f64))
                    }
                    _ => Ok(JsValue::Null),
                }
            }),
        )?;

        let tree_fec = self.tree.clone();
        runtime.register_global_function(
            "__tulpar_elem_get_fec",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let tree = tree_fec.borrow();
                let mut curr = tree.get(NodeId::new(raw_id)).and_then(|n| n.first_child);
                let mut found = None;
                while let Some(cid) = curr {
                    if let Some(n) = tree.get(cid) {
                        if n.data.is_element() {
                            found = Some(cid);
                            break;
                        }
                        curr = n.next_sibling;
                    } else {
                        break;
                    }
                }
                match found {
                    Some(cid) => Ok(JsValue::Number(cid.as_u64() as f64)),
                    None => Ok(JsValue::Null),
                }
            }),
        )?;

        // 6. Install EventTarget listener registration host functions
        let listeners_add = self.listeners.clone();
        runtime.register_global_function(
            "__tulpar_add_event_listener",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let ev_type = match args.get(1) {
                    Some(v) => WebIdl::to_string(v),
                    None => return Ok(JsValue::Undefined),
                };
                if let Some(JsValue::Object(cb_handle)) = args.get(2) {
                    listeners_add
                        .borrow_mut()
                        .entry((raw_id, ev_type))
                        .or_default()
                        .push(*cb_handle);
                }
                Ok(JsValue::Undefined)
            }),
        )?;

        let listeners_rem = self.listeners.clone();
        runtime.register_global_function(
            "__tulpar_remove_event_listener",
            Box::new(move |args| {
                let raw_id = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0) as u64;
                let ev_type = match args.get(1) {
                    Some(v) => WebIdl::to_string(v),
                    None => return Ok(JsValue::Undefined),
                };
                if let Some(JsValue::Object(cb_handle)) = args.get(2) {
                    if let Some(list) = listeners_rem.borrow_mut().get_mut(&(raw_id, ev_type)) {
                        list.retain(|h| h != cb_handle);
                    }
                }
                Ok(JsValue::Undefined)
            }),
        )?;

        // 7. Install WHATWG Fetch Host Function
        let fetch_engine_clone = self.fetch_engine.clone();
        let doc_url_clone = self.document_url.clone();
        runtime.register_global_function(
            "__tulpar_fetch",
            Box::new(move |args| {
                let url_str = match args.get(0) {
                    Some(v) => WebIdl::to_string(v),
                    None => return Ok(JsValue::String(r#"{"error":"Missing URL"}"#.to_string())),
                };
                let method = match args.get(1) {
                    Some(v) => WebIdl::to_string(v),
                    None => "GET".to_string(),
                };
                let headers_json = match args.get(2) {
                    Some(v) => WebIdl::to_string(v),
                    None => "{}".to_string(),
                };
                let body_str = match args.get(3) {
                    Some(JsValue::String(s)) => Some(s.clone().into_bytes()),
                    _ => None,
                };
                let mode_str = match args.get(4) {
                    Some(v) => WebIdl::to_string(v),
                    None => "cors".to_string(),
                };
                let cred_str = match args.get(5) {
                    Some(v) => WebIdl::to_string(v),
                    None => "same-origin".to_string(),
                };

                let base_url = doc_url_clone.borrow().clone();
                let target_url = match TulparUrl::parse(&url_str) {
                    Ok(u) => u,
                    Err(_) => match base_url.join(&url_str) {
                        Ok(joined) => joined,
                        Err(e) => {
                            return Ok(JsValue::String(format!(
                                r#"{{"error":"Invalid URL: {}"}}"#,
                                escape_json(&e.to_string())
                            )))
                        }
                    },
                };

                let client_origin = base_url.origin();
                let mut req = FetchRequest::new(target_url, client_origin);
                req.method = method;
                req.mode = RequestMode::parse(&mode_str);
                req.credentials = CredentialsMode::parse(&cred_str);
                req.body = body_str;

                for (k, v) in parse_simple_json_map(&headers_json) {
                    req.headers.set(k, v);
                }

                match fetch_engine_clone.fetch(&req) {
                    Ok(resp) => {
                        let mut header_entries = Vec::new();
                        for (k, v) in resp.headers.iter() {
                            for val in v {
                                header_entries.push(format!(
                                    "\"{}\":\"{}\"",
                                    escape_json(k.as_str()),
                                    escape_json(val)
                                ));
                            }
                        }
                        let headers_json_str = format!("{{{}}}", header_entries.join(","));
                        let json_result = format!(
                            r#"{{"status":{},"statusText":"{}","ok":{},"bodyText":"{}","headers":{}}}"#,
                            resp.status,
                            escape_json(&resp.status_text),
                            resp.ok,
                            escape_json(&resp.text()),
                            headers_json_str
                        );
                        Ok(JsValue::String(json_result))
                    }
                    Err(err) => Ok(JsValue::String(format!(
                        r#"{{"error":"{}"}}"#,
                        escape_json(&err.to_string())
                    ))),
                }
            }),
        )?;

        // 8. Install Web Storage Host Functions (localStorage & sessionStorage)
        let storage_engine_get = self.storage_engine.clone();
        let doc_url_get = self.document_url.clone();
        let session_id_get = self.session_id.clone();
        runtime.register_global_function(
            "__tulpar_storage_get_item",
            Box::new(move |args| {
                let is_session = args.get(0).and_then(|v| v.as_boolean()).unwrap_or(false);
                let key = match args.get(1) {
                    Some(v) => WebIdl::to_string(v),
                    None => return Ok(JsValue::Null),
                };
                let origin = doc_url_get.borrow().origin().ascii_serialization();
                let partition = StoragePartitionKey::for_origin(origin);

                let res = if is_session {
                    storage_engine_get.get_session_storage(&session_id_get, &partition, &key)
                } else {
                    storage_engine_get.get_local_storage(&partition, &key)
                };

                match res {
                    Ok(Some(val)) => Ok(JsValue::String(val)),
                    _ => Ok(JsValue::Null),
                }
            }),
        )?;

        let storage_engine_set = self.storage_engine.clone();
        let doc_url_set = self.document_url.clone();
        let session_id_set = self.session_id.clone();
        runtime.register_global_function(
            "__tulpar_storage_set_item",
            Box::new(move |args| {
                let is_session = args.get(0).and_then(|v| v.as_boolean()).unwrap_or(false);
                let key = match args.get(1) {
                    Some(v) => WebIdl::to_string(v),
                    None => return Ok(JsValue::Null),
                };
                let value = match args.get(2) {
                    Some(v) => WebIdl::to_string(v),
                    None => "undefined".to_string(),
                };
                let origin = doc_url_set.borrow().origin().ascii_serialization();
                let partition = StoragePartitionKey::for_origin(origin);

                let res = if is_session {
                    storage_engine_set.set_session_storage(
                        &session_id_set,
                        &partition,
                        &key,
                        &value,
                    )
                } else {
                    storage_engine_set.set_local_storage(&partition, &key, &value)
                };

                match res {
                    Ok(_) => Ok(JsValue::Null),
                    Err(e) => Ok(JsValue::String(e.to_string())),
                }
            }),
        )?;

        let storage_engine_rem = self.storage_engine.clone();
        let doc_url_rem = self.document_url.clone();
        let session_id_rem = self.session_id.clone();
        runtime.register_global_function(
            "__tulpar_storage_remove_item",
            Box::new(move |args| {
                let is_session = args.get(0).and_then(|v| v.as_boolean()).unwrap_or(false);
                let key = match args.get(1) {
                    Some(v) => WebIdl::to_string(v),
                    None => return Ok(JsValue::Undefined),
                };
                let origin = doc_url_rem.borrow().origin().ascii_serialization();
                let partition = StoragePartitionKey::for_origin(origin);

                if is_session {
                    let _ = storage_engine_rem.remove_session_storage(
                        &session_id_rem,
                        &partition,
                        &key,
                    );
                } else {
                    let _ = storage_engine_rem.remove_local_storage(&partition, &key);
                }
                Ok(JsValue::Undefined)
            }),
        )?;

        let storage_engine_clear = self.storage_engine.clone();
        let doc_url_clear = self.document_url.clone();
        let session_id_clear = self.session_id.clone();
        runtime.register_global_function(
            "__tulpar_storage_clear",
            Box::new(move |args| {
                let is_session = args.get(0).and_then(|v| v.as_boolean()).unwrap_or(false);
                let origin = doc_url_clear.borrow().origin().ascii_serialization();
                let partition = StoragePartitionKey::for_origin(origin);

                if is_session {
                    let _ =
                        storage_engine_clear.clear_session_storage(&session_id_clear, &partition);
                } else {
                    let _ = storage_engine_clear.clear_local_storage(&partition);
                }
                Ok(JsValue::Undefined)
            }),
        )?;

        let storage_engine_key = self.storage_engine.clone();
        let doc_url_key = self.document_url.clone();
        let session_id_key = self.session_id.clone();
        runtime.register_global_function(
            "__tulpar_storage_key",
            Box::new(move |args| {
                let is_session = args.get(0).and_then(|v| v.as_boolean()).unwrap_or(false);
                let idx = args.get(1).and_then(|v| v.as_number()).unwrap_or(0.0) as usize;
                let origin = doc_url_key.borrow().origin().ascii_serialization();
                let partition = StoragePartitionKey::for_origin(origin);

                let res = if is_session {
                    storage_engine_key.get_session_storage_key_at(&session_id_key, &partition, idx)
                } else {
                    storage_engine_key.get_local_storage_key_at(&partition, idx)
                };

                match res {
                    Ok(Some(k)) => Ok(JsValue::String(k)),
                    _ => Ok(JsValue::Null),
                }
            }),
        )?;

        let storage_engine_len = self.storage_engine.clone();
        let doc_url_len = self.document_url.clone();
        let session_id_len = self.session_id.clone();
        runtime.register_global_function(
            "__tulpar_storage_length",
            Box::new(move |args| {
                let is_session = args.get(0).and_then(|v| v.as_boolean()).unwrap_or(false);
                let origin = doc_url_len.borrow().origin().ascii_serialization();
                let partition = StoragePartitionKey::for_origin(origin);

                let len = if is_session {
                    storage_engine_len
                        .get_session_storage_len(&session_id_len, &partition)
                        .unwrap_or(0)
                } else {
                    storage_engine_len
                        .get_local_storage_len(&partition)
                        .unwrap_or(0)
                };
                Ok(JsValue::Number(len as f64))
            }),
        )?;

        // 9. Install W3C Permission Query Host Function
        let perm_mgr = self.permission_manager.clone();
        let doc_url_perm = self.document_url.clone();
        runtime.register_global_function(
            "__tulpar_permission_query",
            Box::new(move |args| {
                let name = match args.get(0) {
                    Some(v) => WebIdl::to_string(v),
                    None => {
                        return Err(JsError::type_error(
                            "Permission descriptor name is required",
                        ))
                    }
                };
                let perm_type = match PermissionType::from_name(&name) {
                    Some(pt) => pt,
                    None => {
                        return Err(JsError::type_error(format!(
                            "'{}' is not a valid PermissionName",
                            name
                        )))
                    }
                };
                let origin = doc_url_perm.borrow().origin().ascii_serialization();
                let desc = PermissionDescriptor {
                    permission: perm_type,
                    origin,
                    top_level_origin: None,
                };
                let state = perm_mgr.lock().unwrap().query(&desc);
                Ok(JsValue::String(state.as_str().to_string()))
            }),
        )?;

        // 10. Execute the ECMAScript DOM Environment Bootstrap Script
        // This installs Event, CustomEvent, Node, Element, Element.prototype, wrapperCache, and document
        let bootstrap_script = r##"
            (function() {
                // 1. Window alias
                globalThis.window = globalThis;

                // 2. Console API
                globalThis.console = {
                    log: function() {
                        var parts = [];
                        for (var i = 0; i < arguments.length; i++) {
                            parts.push(String(arguments[i]));
                        }
                        __tulpar_console_log.apply(null, parts);
                    }
                };

                // 3. Microtasks & Timers
                globalThis.queueMicrotask = function(fn) {
                    if (typeof fn !== 'function') {
                        throw new TypeError("queueMicrotask: argument 1 is not a function");
                    }
                    __tulpar_queue_microtask(fn);
                };

                globalThis.setTimeout = function(fn, delay) {
                    return __tulpar_set_timeout(fn, delay !== undefined ? Number(delay) : 0);
                };

                globalThis.clearTimeout = function(id) {
                    return __tulpar_clear_timeout(Number(id));
                };

                // 4. Event & CustomEvent Constructors
                globalThis.Event = function Event(type, options) {
                    if (!(this instanceof Event)) {
                        return new Event(type, options);
                    }
                    this.type = String(type);
                    this.bubbles = Boolean(options && options.bubbles);
                    this.cancelable = options && options.cancelable !== undefined ? Boolean(options.cancelable) : true;
                    this.defaultPrevented = false;
                    this.target = null;
                    this.preventDefault = function() {
                        if (this.cancelable) {
                            this.defaultPrevented = true;
                        }
                    };
                };

                globalThis.CustomEvent = function CustomEvent(type, options) {
                    if (!(this instanceof CustomEvent)) {
                        return new CustomEvent(type, options);
                    }
                    Event.call(this, type, options);
                    this.detail = options && options.detail !== undefined ? options.detail : null;
                };
                Object.setPrototypeOf(CustomEvent.prototype, Event.prototype);

                // 5. DOM Prototypes & Wrapper Cache
                function Node() {}
                function Element() {}
                Element.prototype = Object.create(Node.prototype);
                Element.prototype.constructor = Element;

                var wrapperCache = new Map();

                function getOrMakeWrapper(nodeId) {
                    if (nodeId === null || nodeId === undefined) return null;
                    if (wrapperCache.has(nodeId)) {
                        return wrapperCache.get(nodeId);
                    }
                    var w = Object.create(Element.prototype);
                    w.__nodeId = nodeId;
                    wrapperCache.set(nodeId, w);
                    return w;
                }

                Object.defineProperty(Element.prototype, "tagName", {
                    get: function() { return __tulpar_elem_get_tag(this.__nodeId); },
                    configurable: true,
                    enumerable: true
                });

                Object.defineProperty(Element.prototype, "id", {
                    get: function() { return __tulpar_elem_get_id(this.__nodeId); },
                    set: function(v) { __tulpar_elem_set_id(this.__nodeId, String(v)); },
                    configurable: true,
                    enumerable: true
                });

                Object.defineProperty(Element.prototype, "className", {
                    get: function() { return __tulpar_elem_get_class(this.__nodeId); },
                    set: function(v) { __tulpar_elem_set_class(this.__nodeId, String(v)); },
                    configurable: true,
                    enumerable: true
                });

                Element.prototype.getAttribute = function(name) {
                    return __tulpar_elem_get_attr(this.__nodeId, String(name));
                };

                Element.prototype.setAttribute = function(name, val) {
                    __tulpar_elem_set_attr(this.__nodeId, String(name), String(val));
                };

                Element.prototype.removeAttribute = function(name) {
                    __tulpar_elem_rem_attr(this.__nodeId, String(name));
                };

                Element.prototype.hasAttribute = function(name) {
                    return __tulpar_elem_has_attr(this.__nodeId, String(name));
                };

                Element.prototype.appendChild = function(child) {
                    if (!child || typeof child !== 'object' || child.__nodeId === undefined) {
                        throw new TypeError("appendChild: parameter 1 is not a Node");
                    }
                    __tulpar_elem_append_child(this.__nodeId, child.__nodeId);
                    return child;
                };

                Element.prototype.removeChild = function(child) {
                    if (!child || typeof child !== 'object' || child.__nodeId === undefined) {
                        throw new TypeError("removeChild: parameter 1 is not a Node");
                    }
                    var err = __tulpar_elem_remove_child(this.__nodeId, child.__nodeId);
                    if (err) {
                        var parts = err.split(':');
                        var errName = parts[0].trim();
                        var errMsg = (parts[1] || "").trim();
                        var e = new Error(errMsg);
                        e.name = errName;
                        throw e;
                    }
                    return child;
                };

                Object.defineProperty(Element.prototype, "textContent", {
                    get: function() { return __tulpar_elem_get_tc(this.__nodeId); },
                    set: function(v) { __tulpar_elem_set_tc(this.__nodeId, String(v)); },
                    configurable: true,
                    enumerable: true
                });

                Object.defineProperty(Element.prototype, "innerHTML", {
                    get: function() { return __tulpar_elem_get_ih(this.__nodeId); },
                    set: function(v) { __tulpar_elem_set_ih(this.__nodeId, String(v)); },
                    configurable: true,
                    enumerable: true
                });

                Object.defineProperty(Element.prototype, "parentNode", {
                    get: function() {
                        var pid = __tulpar_elem_get_parent(this.__nodeId);
                        return getOrMakeWrapper(pid);
                    },
                    configurable: true,
                    enumerable: true
                });

                Object.defineProperty(Element.prototype, "firstElementChild", {
                    get: function() {
                        var cid = __tulpar_elem_get_fec(this.__nodeId);
                        return getOrMakeWrapper(cid);
                    },
                    configurable: true,
                    enumerable: true
                });

                Element.prototype.addEventListener = function(type, listener) {
                    if (typeof listener !== 'function') return;
                    if (!this.__listeners) this.__listeners = {};
                    if (!this.__listeners[type]) this.__listeners[type] = [];
                    this.__listeners[type].push(listener);
                    __tulpar_add_event_listener(this.__nodeId, String(type), listener);
                };

                Element.prototype.removeEventListener = function(type, listener) {
                    if (this.__listeners && this.__listeners[type]) {
                        var idx = this.__listeners[type].indexOf(listener);
                        if (idx !== -1) {
                            this.__listeners[type].splice(idx, 1);
                        }
                    }
                    __tulpar_remove_event_listener(this.__nodeId, String(type), listener);
                };

                Element.prototype.dispatchEvent = function(event) {
                    if (!event || typeof event !== 'object') return false;
                    event.target = this;
                    if (this.__listeners && this.__listeners[event.type]) {
                        var cbs = this.__listeners[event.type].slice();
                        for (var i = 0; i < cbs.length; i++) {
                            try {
                                cbs[i].call(this, event);
                            } catch (e) {
                                console.log("Event dispatch error: " + e);
                            }
                        }
                    }
                    return !event.defaultPrevented;
                };

                // Canvas 2D API Binding
                function CanvasRenderingContext2D(canvas) {
                    this.canvas = canvas;
                    this.fillStyle = "#000000";
                    this.strokeStyle = "#000000";
                    this.lineWidth = 1;
                    this.globalAlpha = 1.0;
                    this._ops = [];
                }
                CanvasRenderingContext2D.prototype.fillRect = function(x, y, w, h) {
                    this._ops.push({ op: "fillRect", x: Number(x), y: Number(y), w: Number(w), h: Number(h), fillStyle: this.fillStyle, alpha: this.globalAlpha });
                };
                CanvasRenderingContext2D.prototype.strokeRect = function(x, y, w, h) {
                    this._ops.push({ op: "strokeRect", x: Number(x), y: Number(y), w: Number(w), h: Number(h), strokeStyle: this.strokeStyle, lineWidth: this.lineWidth });
                };
                CanvasRenderingContext2D.prototype.clearRect = function(x, y, w, h) {
                    this._ops.push({ op: "clearRect", x: Number(x), y: Number(y), w: Number(w), h: Number(h) });
                };
                CanvasRenderingContext2D.prototype.save = function() {
                    this._ops.push({ op: "save", fillStyle: this.fillStyle, strokeStyle: this.strokeStyle, lineWidth: this.lineWidth, alpha: this.globalAlpha });
                };
                CanvasRenderingContext2D.prototype.restore = function() {
                    this._ops.push({ op: "restore" });
                };
                CanvasRenderingContext2D.prototype.translate = function(tx, ty) {
                    this._ops.push({ op: "translate", tx: Number(tx), ty: Number(ty) });
                };
                CanvasRenderingContext2D.prototype.scale = function(sx, sy) {
                    this._ops.push({ op: "scale", sx: Number(sx), sy: Number(sy) });
                };
                CanvasRenderingContext2D.prototype.rotate = function(angle) {
                    this._ops.push({ op: "rotate", angle: Number(angle) });
                };
                CanvasRenderingContext2D.prototype.resetTransform = function() {
                    this._ops.push({ op: "resetTransform" });
                };
                CanvasRenderingContext2D.prototype.beginPath = function() {
                    this._ops.push({ op: "beginPath" });
                };
                CanvasRenderingContext2D.prototype.moveTo = function(x, y) {
                    this._ops.push({ op: "moveTo", x: Number(x), y: Number(y) });
                };
                CanvasRenderingContext2D.prototype.lineTo = function(x, y) {
                    this._ops.push({ op: "lineTo", x: Number(x), y: Number(y) });
                };
                CanvasRenderingContext2D.prototype.rect = function(x, y, w, h) {
                    this._ops.push({ op: "rect", x: Number(x), y: Number(y), w: Number(w), h: Number(h) });
                };
                CanvasRenderingContext2D.prototype.closePath = function() {
                    this._ops.push({ op: "closePath" });
                };
                CanvasRenderingContext2D.prototype.fill = function() {
                    this._ops.push({ op: "fill", fillStyle: this.fillStyle, alpha: this.globalAlpha });
                };
                CanvasRenderingContext2D.prototype.stroke = function() {
                    this._ops.push({ op: "stroke", strokeStyle: this.strokeStyle, lineWidth: this.lineWidth });
                };
                CanvasRenderingContext2D.prototype.getImageData = function(sx, sy, sw, sh) {
                    return { width: Number(sw), height: Number(sh), data: new Uint8ClampedArray(Number(sw) * Number(sh) * 4) };
                };
                CanvasRenderingContext2D.prototype.putImageData = function(imgData, dx, dy) {
                    this._ops.push({ op: "putImageData", dx: Number(dx), dy: Number(dy) });
                };

                globalThis.CanvasRenderingContext2D = CanvasRenderingContext2D;

                Element.prototype.getContext = function(type) {
                    if (this.tagName === "CANVAS" && String(type).toLowerCase() === "2d") {
                        if (!this.__ctx2d) {
                            this.__ctx2d = new CanvasRenderingContext2D(this);
                        }
                        return this.__ctx2d;
                    }
                    return null;
                };

                // Media Element API Bindings (<video> and <audio>)
                Element.prototype.play = function() {
                    this._paused = false;
                    return Promise.resolve();
                };
                Element.prototype.pause = function() {
                    this._paused = true;
                };
                Object.defineProperty(Element.prototype, "paused", {
                    get: function() { return this._paused !== undefined ? this._paused : true; },
                    configurable: true,
                    enumerable: true
                });
                Object.defineProperty(Element.prototype, "currentTime", {
                    get: function() { return this._currentTime || 0; },
                    set: function(v) { this._currentTime = Number(v) || 0; },
                    configurable: true,
                    enumerable: true
                });
                Object.defineProperty(Element.prototype, "duration", {
                    get: function() { return this._duration || 0; },
                    set: function(v) { this._duration = Number(v) || 0; },
                    configurable: true,
                    enumerable: true
                });
                Object.defineProperty(Element.prototype, "volume", {
                    get: function() { return this._volume !== undefined ? this._volume : 1.0; },
                    set: function(v) { this._volume = Math.max(0, Math.min(1, Number(v) || 0)); },
                    configurable: true,
                    enumerable: true
                });
                Object.defineProperty(Element.prototype, "muted", {
                    get: function() { return this._muted || false; },
                    set: function(v) { this._muted = Boolean(v); },
                    configurable: true,
                    enumerable: true
                });

                // 6. Document Host Object
                function Document() {}
                Document.prototype = Object.create(Node.prototype);
                var doc = new Document();
                doc.__nodeId = 0;

                Object.defineProperty(doc, "title", {
                    get: function() { return __tulpar_doc_get_title(); },
                    set: function(v) { __tulpar_doc_set_title(String(v)); },
                    configurable: true,
                    enumerable: true
                });

                doc.getElementById = function(id) {
                    var nid = __tulpar_doc_get_element_by_id(String(id));
                    return getOrMakeWrapper(nid);
                };

                doc.createElement = function(tag) {
                    var nid = __tulpar_doc_create_element(String(tag));
                    return getOrMakeWrapper(nid);
                };

                doc.createTextNode = function(text) {
                    var nid = __tulpar_doc_create_text_node(String(text));
                    return getOrMakeWrapper(nid);
                };

                Object.defineProperty(doc, "body", {
                    get: function() {
                        var bid = __tulpar_doc_get_body();
                        return getOrMakeWrapper(bid);
                    },
                    configurable: true,
                    enumerable: true
                });

                Object.defineProperty(doc, "head", {
                    get: function() {
                        var hid = __tulpar_doc_get_head();
                        return getOrMakeWrapper(hid);
                    },
                    configurable: true,
                    enumerable: true
                });

                Object.defineProperty(doc, "documentElement", {
                    get: function() {
                        var did = __tulpar_doc_get_document_element();
                        return getOrMakeWrapper(did);
                    },
                    configurable: true,
                    enumerable: true
                });

                doc.querySelector = function(sel) {
                    var nid = __tulpar_doc_query_selector(String(sel));
                    return getOrMakeWrapper(nid);
                };

                doc.addEventListener = Element.prototype.addEventListener;
                doc.removeEventListener = Element.prototype.removeEventListener;
                doc.dispatchEvent = Element.prototype.dispatchEvent;

                // 7. WHATWG Fetch API
                globalThis.fetch = function(input, init) {
                    return new Promise(function(resolve, reject) {
                        try {
                            var urlStr = typeof input === 'string' ? input : (input && input.url ? input.url : String(input));
                            var options = init || {};
                            var method = options.method ? String(options.method) : "GET";
                            var headersObj = {};
                            if (options.headers) {
                                for (var k in options.headers) {
                                    headersObj[k] = String(options.headers[k]);
                                }
                            }
                            var body = options.body !== undefined && options.body !== null ? String(options.body) : null;
                            var mode = options.mode ? String(options.mode) : "cors";
                            var credentials = options.credentials ? String(options.credentials) : "same-origin";

                            var rawJson = __tulpar_fetch(urlStr, method, JSON.stringify(headersObj), body, mode, credentials);
                            var rawResp = JSON.parse(rawJson);

                            if (rawResp.error) {
                                reject(new TypeError("Failed to fetch: " + rawResp.error));
                                return;
                            }

                            var resp = {
                                status: rawResp.status,
                                statusText: rawResp.statusText,
                                ok: Boolean(rawResp.ok),
                                headers: {
                                    get: function(name) {
                                        return rawResp.headers[String(name).toLowerCase()] || null;
                                    }
                                },
                                text: function() {
                                    return Promise.resolve(rawResp.bodyText);
                                },
                                json: function() {
                                    return new Promise(function(res, rej) {
                                        try {
                                            res(JSON.parse(rawResp.bodyText));
                                        } catch (e) {
                                            rej(e);
                                        }
                                    });
                                }
                            };
                            resolve(resp);
                        } catch (err) {
                            reject(new TypeError("Fetch execution error: " + err));
                        }
                    });
                };

                // 8. Web Storage (HTML §11.2)
                function Storage(isSession) {
                    this._isSession = Boolean(isSession);
                }
                Storage.prototype.getItem = function(key) {
                    return __tulpar_storage_get_item(this._isSession, String(key));
                };
                Storage.prototype.setItem = function(key, val) {
                    var err = __tulpar_storage_set_item(this._isSession, String(key), String(val));
                    if (err !== null && err !== undefined) {
                        var e = new Error(err);
                        e.name = "QuotaExceededError";
                        throw e;
                    }
                };
                Storage.prototype.removeItem = function(key) {
                    __tulpar_storage_remove_item(this._isSession, String(key));
                };
                Storage.prototype.clear = function() {
                    __tulpar_storage_clear(this._isSession);
                };
                Storage.prototype.key = function(idx) {
                    return __tulpar_storage_key(this._isSession, Number(idx));
                };
                Object.defineProperty(Storage.prototype, 'length', {
                    get: function() {
                        return __tulpar_storage_length(this._isSession);
                    },
                    configurable: true,
                    enumerable: true
                });

                globalThis.Storage = Storage;
                globalThis.localStorage = new Storage(false);
                globalThis.sessionStorage = new Storage(true);

                // 10. Navigator and Permissions API
                globalThis.navigator = {
                    permissions: {
                        query: function(desc) {
                            if (!desc || typeof desc.name !== "string") {
                                return Promise.reject(new TypeError("Failed to execute 'query' on 'Permissions': parameter 1 is not a valid PermissionDescriptor"));
                            }
                            try {
                                var state = __tulpar_permission_query(desc.name);
                                return Promise.resolve({ state: state });
                            } catch (e) {
                                return Promise.reject(e);
                            }
                        }
                    }
                };

                globalThis.Node = Node;
                globalThis.Element = Element;
                globalThis.document = doc;

                // 11. URL and URLSearchParams
                function URLSearchParams(init) {
                    this._entries = [];
                    if (typeof init === "string") {
                        var q = init.indexOf("?") === 0 ? init.slice(1) : init;
                        if (q.length > 0) {
                            var pairs = q.split("&");
                            for (var i = 0; i < pairs.length; i++) {
                                var p = pairs[i].split("=");
                                this._entries.push([p[0] || "", p[1] || ""]);
                            }
                        }
                    } else if (Array.isArray(init)) {
                        for (var i = 0; i < init.length; i++) {
                            this._entries.push([String(init[i][0]), String(init[i][1])]);
                        }
                    }
                }
                URLSearchParams.prototype.get = function(name) {
                    for (var i = 0; i < this._entries.length; i++) {
                        if (this._entries[i][0] === name) return this._entries[i][1];
                    }
                    return null;
                };
                URLSearchParams.prototype.getAll = function(name) {
                    var res = [];
                    for (var i = 0; i < this._entries.length; i++) {
                        if (this._entries[i][0] === name) res.push(this._entries[i][1]);
                    }
                    return res;
                };
                URLSearchParams.prototype.has = function(name) {
                    for (var i = 0; i < this._entries.length; i++) {
                        if (this._entries[i][0] === name) return true;
                    }
                    return false;
                };
                URLSearchParams.prototype.set = function(name, val) {
                    var found = false;
                    for (var i = 0; i < this._entries.length; i++) {
                        if (this._entries[i][0] === name) {
                            if (!found) {
                                this._entries[i][1] = String(val);
                                found = true;
                            } else {
                                this._entries.splice(i, 1);
                                i--;
                            }
                        }
                    }
                    if (!found) this._entries.push([String(name), String(val)]);
                };
                URLSearchParams.prototype.append = function(name, val) {
                    this._entries.push([String(name), String(val)]);
                };
                URLSearchParams.prototype.delete = function(name) {
                    for (var i = 0; i < this._entries.length; i++) {
                        if (this._entries[i][0] === name) {
                            this._entries.splice(i, 1);
                            i--;
                        }
                    }
                };
                URLSearchParams.prototype.toString = function() {
                    var pairs = [];
                    for (var i = 0; i < this._entries.length; i++) {
                        pairs.push(this._entries[i][0] + "=" + this._entries[i][1]);
                    }
                    return pairs.join("&");
                };
                globalThis.URLSearchParams = URLSearchParams;

                function URL(url, base) {
                    var full = url;
                    if (base) {
                        if (url.indexOf("http://") !== 0 && url.indexOf("https://") !== 0) {
                            var b = base.slice(-1) === "/" ? base : base + "/";
                            full = b + url;
                        }
                    }
                    this.href = full;
                    var protoIdx = full.indexOf("://");
                    this.protocol = protoIdx !== -1 ? full.slice(0, protoIdx + 1) : "";
                    var rest = protoIdx !== -1 ? full.slice(protoIdx + 3) : full;
                    var slashIdx = rest.indexOf("/");
                    var authority = slashIdx !== -1 ? rest.slice(0, slashIdx) : rest;
                    var pathQueryHash = slashIdx !== -1 ? rest.slice(slashIdx) : "/";
                    this.host = authority;
                    this.hostname = authority.split(":")[0];
                    this.port = authority.split(":")[1] || "";
                    this.origin = this.protocol + "//" + this.host;

                    var hashIdx = pathQueryHash.indexOf("#");
                    this.hash = hashIdx !== -1 ? pathQueryHash.slice(hashIdx) : "";
                    var pathQuery = hashIdx !== -1 ? pathQueryHash.slice(0, hashIdx) : pathQueryHash;

                    var queryIdx = pathQuery.indexOf("?");
                    this.search = queryIdx !== -1 ? pathQuery.slice(queryIdx) : "";
                    this.pathname = queryIdx !== -1 ? pathQuery.slice(0, queryIdx) : pathQuery;
                    this.searchParams = new URLSearchParams(this.search);
                }
                globalThis.URL = URL;

                // 12. History API
                function History() {
                    this.length = 1;
                    this.state = null;
                }
                History.prototype.pushState = function(state, title, url) {
                    this.state = state;
                    this.length++;
                };
                History.prototype.replaceState = function(state, title, url) {
                    this.state = state;
                };
                History.prototype.back = function() {};
                History.prototype.forward = function() {};
                History.prototype.go = function(delta) {};
                globalThis.History = History;
                globalThis.history = new History();

                // 13. WebSocket API
                function WebSocket(url) {
                    if (url.indexOf("ws://") !== 0 && url.indexOf("wss://") !== 0) {
                        throw new SyntaxError("The URL scheme must be 'ws' or 'wss'");
                    }
                    this.url = url;
                    this.readyState = 0; // CONNECTING
                    this.onopen = null;
                    this.onmessage = null;
                    this.onerror = null;
                    this.onclose = null;
                }
                WebSocket.CONNECTING = 0;
                WebSocket.OPEN = 1;
                WebSocket.CLOSING = 2;
                WebSocket.CLOSED = 3;
                WebSocket.prototype.send = function(data) {
                    if (this.readyState !== 1) throw new Error("InvalidStateError: WebSocket is not open");
                };
                WebSocket.prototype.close = function(code, reason) {
                    this.readyState = 3;
                };
                globalThis.WebSocket = WebSocket;

                // 14. WHATWG Streams API
                function ReadableStream(underlyingSource) {
                    this.locked = false;
                    this._queue = [];
                    this._closed = false;
                    var self = this;
                    var controller = {
                        enqueue: function(chunk) {
                            if (self._closed) throw new TypeError("Cannot enqueue chunk into closed ReadableStream");
                            self._queue.push(chunk);
                        },
                        close: function() {
                            self._closed = true;
                        },
                        error: function(e) {
                            self._error = e;
                        }
                    };
                    if (underlyingSource && typeof underlyingSource.start === "function") {
                        underlyingSource.start(controller);
                    }
                }
                ReadableStream.prototype.getReader = function() {
                    if (this.locked) throw new TypeError("ReadableStream is locked");
                    this.locked = true;
                    var stream = this;
                    return {
                        read: function() {
                            if (stream._queue.length > 0) {
                                return Promise.resolve({ value: stream._queue.shift(), done: false });
                            } else if (stream._closed) {
                                return Promise.resolve({ value: undefined, done: true });
                            } else {
                                return Promise.resolve({ value: undefined, done: false });
                            }
                        },
                        releaseLock: function() {
                            stream.locked = false;
                        }
                    };
                };
                ReadableStream.prototype.pipeTo = function(dest) {
                    var reader = this.getReader();
                    var writer = dest.getWriter();
                    function pump() {
                        return reader.read().then(function(res) {
                            if (res.done) {
                                return writer.close();
                            }
                            return writer.write(res.value).then(pump);
                        });
                    }
                    return pump();
                };
                globalThis.ReadableStream = ReadableStream;

                function WritableStream() {
                    this.locked = false;
                    this._written = [];
                    this._closed = false;
                }
                WritableStream.prototype.getWriter = function() {
                    if (this.locked) throw new TypeError("WritableStream is locked");
                    this.locked = true;
                    var stream = this;
                    return {
                        write: function(chunk) {
                            if (stream._closed) return Promise.reject(new TypeError("Stream closed"));
                            stream._written.push(chunk);
                            return Promise.resolve();
                        },
                        close: function() {
                            stream._closed = true;
                            stream.locked = false;
                            return Promise.resolve();
                        },
                        releaseLock: function() {
                            stream.locked = false;
                        }
                    };
                };
                globalThis.WritableStream = WritableStream;

                function TransformStream() {
                    var self = this;
                    this.writable = new WritableStream();
                    this.readable = new ReadableStream({
                        start: function(controller) {
                            self._controller = controller;
                        }
                    });
                }
                globalThis.TransformStream = TransformStream;

                // 15. Observers API
                function MutationObserver(callback) {
                    this._callback = callback;
                    this._records = [];
                }
                MutationObserver.prototype.observe = function(target, options) {};
                MutationObserver.prototype.disconnect = function() { this._records = []; };
                MutationObserver.prototype.takeRecords = function() {
                    var r = this._records;
                    this._records = [];
                    return r;
                };
                globalThis.MutationObserver = MutationObserver;

                function ResizeObserver(callback) {
                    this._callback = callback;
                }
                ResizeObserver.prototype.observe = function(target) {};
                ResizeObserver.prototype.unobserve = function(target) {};
                ResizeObserver.prototype.disconnect = function() {};
                globalThis.ResizeObserver = ResizeObserver;

                function IntersectionObserver(callback, options) {
                    this._callback = callback;
                    this.thresholds = (options && options.threshold) ? (Array.isArray(options.threshold) ? options.threshold : [options.threshold]) : [0];
                }
                IntersectionObserver.prototype.observe = function(target) {};
                IntersectionObserver.prototype.unobserve = function(target) {};
                IntersectionObserver.prototype.disconnect = function() {};
                globalThis.IntersectionObserver = IntersectionObserver;

                // 16. AbortController & AbortSignal
                function AbortSignal() {
                    this.aborted = false;
                    this.reason = undefined;
                    this.onabort = null;
                }
                AbortSignal.prototype.throwIfAborted = function() {
                    if (this.aborted) throw this.reason || new Error("AbortError");
                };
                globalThis.AbortSignal = AbortSignal;

                function AbortController() {
                    this.signal = new AbortSignal();
                }
                AbortController.prototype.abort = function(reason) {
                    if (!this.signal.aborted) {
                        this.signal.aborted = true;
                        this.signal.reason = reason || new Error("The operation was aborted");
                        if (typeof this.signal.onabort === "function") {
                            this.signal.onabort(new Event("abort"));
                        }
                    }
                };
                globalThis.AbortController = AbortController;

                // 17. BroadcastChannel & MessageChannel
                function BroadcastChannel(name) {
                    this.name = String(name);
                    this.onmessage = null;
                }
                BroadcastChannel.prototype.postMessage = function(msg) {};
                BroadcastChannel.prototype.close = function() {};
                globalThis.BroadcastChannel = BroadcastChannel;

                function MessagePort() {
                    this.onmessage = null;
                }
                MessagePort.prototype.postMessage = function(msg) {};
                MessagePort.prototype.close = function() {};

                function MessageChannel() {
                    this.port1 = new MessagePort();
                    this.port2 = new MessagePort();
                }
                globalThis.MessageChannel = MessageChannel;

                // 18. Performance API
                globalThis.performance = {
                    _start: Date.now(),
                    now: function() { return Date.now() - this._start; },
                    mark: function(name) {},
                    measure: function(name) {}
                };

                // 19. Web Components & Shadow DOM
                function ShadowRoot(host, mode) {
                    this.host = host;
                    this.mode = mode;
                }
                Element.prototype.attachShadow = function(init) {
                    var mode = (init && init.mode) || "open";
                    var shadow = new ShadowRoot(this, mode);
                    this.shadowRoot = mode === "open" ? shadow : null;
                    return shadow;
                };

                function CustomElementRegistry() {
                    this._defs = new Map();
                }
                CustomElementRegistry.prototype.define = function(name, constructor) {
                    if (name.indexOf("-") === -1) throw new SyntaxError("Custom element name must contain hyphen");
                    if (this._defs.has(name)) throw new Error("NotSupportedError: already defined");
                    this._defs.set(name, constructor);
                };
                CustomElementRegistry.prototype.get = function(name) {
                    return this._defs.get(name);
                };
                CustomElementRegistry.prototype.whenDefined = function(name) {
                    return Promise.resolve(this._defs.get(name));
                };
                globalThis.customElements = new CustomElementRegistry();
            })();
        "##;

        runtime.execute_script(bootstrap_script)?;

        // Install WebGL 2.0 and WebGPU API Bindings (M025)
        let webgl_webgpu_script = r#"
            (function() {
                function WebGL2RenderingContext(canvas, attrs) {
                    this.canvas = canvas;
                    this.attrs = attrs || {};
                    this._error = 0;
                    this._isLost = false;
                    this._clearColor = [0, 0, 0, 0];
                    this._buffers = {};
                    this._shaders = {};
                    this._programs = {};
                    this._vaos = {};
                    this._nextId = 1;
                    this._currentProgram = null;
                    this._boundArrayBuffer = null;
                }

                var glConstants = {
                    NO_ERROR: 0,
                    INVALID_ENUM: 0x0500,
                    INVALID_VALUE: 0x0501,
                    INVALID_OPERATION: 0x0502,
                    OUT_OF_MEMORY: 0x0505,
                    CONTEXT_LOST_WEBGL: 0x9242,
                    COLOR_BUFFER_BIT: 0x00004000,
                    DEPTH_BUFFER_BIT: 0x00000100,
                    STENCIL_BUFFER_BIT: 0x00000400,
                    TRIANGLES: 0x0004,
                    LINES: 0x0001,
                    POINTS: 0x0000,
                    ARRAY_BUFFER: 0x8892,
                    ELEMENT_ARRAY_BUFFER: 0x8893,
                    STATIC_DRAW: 0x88E4,
                    DYNAMIC_DRAW: 0x88E8,
                    VERTEX_SHADER: 0x8B31,
                    FRAGMENT_SHADER: 0x8B30,
                    COMPILE_STATUS: 0x8B81,
                    LINK_STATUS: 0x8B82,
                    FLOAT: 0x1406,
                    UNSIGNED_BYTE: 0x1401,
                    RGBA: 0x1908,
                    RGB: 0x1907
                };

                for (var key in glConstants) {
                    WebGL2RenderingContext[key] = glConstants[key];
                    WebGL2RenderingContext.prototype[key] = glConstants[key];
                }

                WebGL2RenderingContext.prototype.createBuffer = function() {
                    var id = this._nextId++;
                    this._buffers[id] = { id: id, data: null };
                    return { __id: id };
                };
                WebGL2RenderingContext.prototype.bindBuffer = function(target, buffer) {
                    this._boundArrayBuffer = buffer ? buffer.__id : null;
                };
                WebGL2RenderingContext.prototype.bufferData = function(target, data, usage) {
                    if (this._boundArrayBuffer && this._buffers[this._boundArrayBuffer]) {
                        this._buffers[this._boundArrayBuffer].data = data;
                    }
                };
                WebGL2RenderingContext.prototype.createShader = function(type) {
                    var id = this._nextId++;
                    this._shaders[id] = { id: id, type: type, source: "", compiled: false };
                    return { __id: id };
                };
                WebGL2RenderingContext.prototype.shaderSource = function(shader, source) {
                    if (shader && this._shaders[shader.__id]) {
                        this._shaders[shader.__id].source = String(source);
                    }
                };
                WebGL2RenderingContext.prototype.compileShader = function(shader) {
                    if (shader && this._shaders[shader.__id]) {
                        var src = this._shaders[shader.__id].source;
                        this._shaders[shader.__id].compiled = src.indexOf("main") !== -1;
                    }
                };
                WebGL2RenderingContext.prototype.getShaderParameter = function(shader, pname) {
                    if (shader && this._shaders[shader.__id]) {
                        if (pname === 0x8B81) return this._shaders[shader.__id].compiled;
                    }
                    return null;
                };
                WebGL2RenderingContext.prototype.getShaderInfoLog = function(shader) {
                    return "Tulpar WebGL shader log: ok";
                };
                WebGL2RenderingContext.prototype.createProgram = function() {
                    var id = this._nextId++;
                    this._programs[id] = { id: id, shaders: [], linked: false };
                    return { __id: id };
                };
                WebGL2RenderingContext.prototype.attachShader = function(program, shader) {
                    if (program && shader && this._programs[program.__id]) {
                        this._programs[program.__id].shaders.push(shader.__id);
                    }
                };
                WebGL2RenderingContext.prototype.linkProgram = function(program) {
                    if (program && this._programs[program.__id]) {
                        this._programs[program.__id].linked = true;
                    }
                };
                WebGL2RenderingContext.prototype.getProgramParameter = function(program, pname) {
                    if (program && this._programs[program.__id]) {
                        if (pname === 0x8B82) return this._programs[program.__id].linked;
                    }
                    return null;
                };
                WebGL2RenderingContext.prototype.getProgramInfoLog = function(program) {
                    return "Tulpar WebGL program link log: ok";
                };
                WebGL2RenderingContext.prototype.useProgram = function(program) {
                    this._currentProgram = program ? program.__id : null;
                };
                WebGL2RenderingContext.prototype.createVertexArray = function() {
                    var id = this._nextId++;
                    this._vaos[id] = { id: id };
                    return { __id: id };
                };
                WebGL2RenderingContext.prototype.bindVertexArray = function(vao) {};
                WebGL2RenderingContext.prototype.enableVertexAttribArray = function(index) {};
                WebGL2RenderingContext.prototype.vertexAttribPointer = function(index, size, type, normalized, stride, offset) {};
                WebGL2RenderingContext.prototype.clearColor = function(r, g, b, a) {
                    this._clearColor = [Number(r), Number(g), Number(b), Number(a)];
                };
                WebGL2RenderingContext.prototype.clear = function(mask) {};
                WebGL2RenderingContext.prototype.viewport = function(x, y, w, h) {};
                WebGL2RenderingContext.prototype.drawArrays = function(mode, first, count) {};
                WebGL2RenderingContext.prototype.drawElements = function(mode, count, type, offset) {};
                WebGL2RenderingContext.prototype.readPixels = function(x, y, w, h, format, type, pixels) {
                    if (this.canvas._originClean === false) {
                        throw new Error("SecurityError: The canvas has been tainted by cross-origin data.");
                    }
                    if (pixels && pixels.length !== undefined) {
                        for (var i = 0; i < pixels.length; i += 4) {
                            pixels[i] = Math.round(this._clearColor[0] * 255);
                            pixels[i + 1] = Math.round(this._clearColor[1] * 255);
                            pixels[i + 2] = Math.round(this._clearColor[2] * 255);
                            pixels[i + 3] = Math.round(this._clearColor[3] * 255);
                        }
                    }
                };
                WebGL2RenderingContext.prototype.getError = function() {
                    var err = this._error;
                    this._error = 0;
                    return err;
                };
                WebGL2RenderingContext.prototype.getExtension = function(name) { return null; };
                WebGL2RenderingContext.prototype.isContextLost = function() { return this._isLost; };

                globalThis.WebGL2RenderingContext = WebGL2RenderingContext;
                globalThis.WebGLRenderingContext = WebGL2RenderingContext;

                function GPUCanvasContext(canvas) {
                    this.canvas = canvas;
                    this._format = "rgba8unorm";
                }
                GPUCanvasContext.prototype.configure = function(config) {
                    if (config && config.format) this._format = config.format;
                };
                GPUCanvasContext.prototype.getCurrentTexture = function() {
                    return {
                        width: this.canvas.width || 300,
                        height: this.canvas.height || 150,
                        format: this._format,
                        createView: function() { return {}; }
                    };
                };
                globalThis.GPUCanvasContext = GPUCanvasContext;

                var origGetContext = Element.prototype.getContext;
                Element.prototype.getContext = function(type, attrs) {
                    if (this.tagName !== "CANVAS") return null;
                    var t = String(type).toLowerCase();
                    if (t === "webgl2" || t === "webgl" || t === "experimental-webgl") {
                        if (!this.__ctxgl) this.__ctxgl = new WebGL2RenderingContext(this, attrs);
                        return this.__ctxgl;
                    }
                    if (t === "webgpu") {
                        if (!this.__ctxgpu) this.__ctxgpu = new GPUCanvasContext(this);
                        return this.__ctxgpu;
                    }
                    return origGetContext ? origGetContext.call(this, type, attrs) : null;
                };

                if (globalThis.navigator) {
                    globalThis.navigator.gpu = {
                        requestAdapter: function(options) {
                            var adapter = {
                                name: "Tulpar Hardware Graphics Adapter (wgpu)",
                                features: new Set(["texture-compression-bc", "depth-clip-control", "indirect-first-instance"]),
                                limits: { maxTextureDimension2D: 8192, maxBufferSize: 268435456, maxBindGroups: 4 },
                                isFallbackAdapter: options && options.forceFallbackAdapter === true,
                                requestDevice: function(descriptor) {
                                    var device = {
                                        features: this.features,
                                        limits: this.limits,
                                        queue: { submit: function(commandBuffers) {} },
                                        createShaderModule: function(desc) {
                                            if (!desc || typeof desc.code !== "string") throw new Error("GPUValidationError: code must be a string");
                                            if (desc.code.indexOf("@vertex") === -1 && desc.code.indexOf("@fragment") === -1 && desc.code.indexOf("@compute") === -1) {
                                                throw new Error("GPUValidationError: Missing entry stage");
                                            }
                                            return { __id: 1, code: desc.code };
                                        },
                                        createRenderPipeline: function(desc) { return { __id: 2 }; },
                                        createBuffer: function(desc) { return { __id: 3, size: desc.size, usage: desc.usage }; },
                                        createTexture: function(desc) { return { __id: 4, width: desc.size ? desc.size.width : 100, height: desc.size ? desc.size.height : 100 }; },
                                        createCommandEncoder: function(desc) {
                                            return {
                                                beginRenderPass: function() {
                                                    return { setPipeline: function() {}, setVertexBuffer: function() {}, draw: function() {}, end: function() {} };
                                                },
                                                finish: function() { return {}; }
                                            };
                                        },
                                        destroy: function() { this._lost = true; }
                                    };
                                    return Promise.resolve(device);
                                }
                            };
                            return Promise.resolve(adapter);
                        }
                    };
                }
            })();
        "#;

        runtime.execute_script(webgl_webgpu_script)?;

        // Install WebAssembly MVP API
        let wasm_api = crate::wasm::WasmApi::new();
        wasm_api.install(runtime)?;

        Ok(())
    }
}

// Helper DOM traversal & manipulation functions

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

fn query_selector_single(tree: &DocumentTree, root: NodeId, selector: &str) -> Option<NodeId> {
    let sel = selector.trim();
    if let Some(id) = sel.strip_prefix('#') {
        find_element_by_id(tree, id)
    } else if let Some(cls) = sel.strip_prefix('.') {
        find_element_by_class(tree, root, cls)
    } else {
        find_element_by_tag(tree, sel)
    }
}

fn find_element_by_class(tree: &DocumentTree, root: NodeId, cls: &str) -> Option<NodeId> {
    let mut stack = vec![root];
    while let Some(node_id) = stack.pop() {
        if let Some(node) = tree.get(node_id) {
            if let Some(elem) = node.data.as_element() {
                if let Some(class_attr) = elem.get_attribute("class") {
                    if class_attr.split_whitespace().any(|c| c == cls) {
                        return Some(node_id);
                    }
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
                let html_id =
                    find_element_by_tag(tree, "html").unwrap_or_else(|| tree.document_id());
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

fn copy_parsed_children(
    source_tree: &DocumentTree,
    target_tree: &mut DocumentTree,
    target_parent: NodeId,
) {
    let body_or_root =
        find_element_by_tag(source_tree, "body").unwrap_or_else(|| source_tree.document_id());
    if let Some(root_node) = source_tree.get(body_or_root) {
        let mut curr = root_node.first_child;
        while let Some(cid) = curr {
            let copied_id = deep_copy_node(source_tree, cid, target_tree);
            let _ = target_tree.append_child(target_parent, copied_id);
            curr = source_tree.get(cid).and_then(|n| n.next_sibling);
        }
    }
}

fn deep_copy_node(
    source_tree: &DocumentTree,
    source_id: NodeId,
    target_tree: &mut DocumentTree,
) -> NodeId {
    let source_node = source_tree
        .get(source_id)
        .expect("Node must exist in source tree");
    let target_id = match &source_node.data {
        NodeData::Element(elem) => {
            let new_id = target_tree.create_element(&elem.tag_name, elem.namespace);
            if let Some(target_elem) = target_tree
                .get_mut(new_id)
                .and_then(|n| n.data.as_element_mut())
            {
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

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn parse_simple_json_map(json: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    let trimmed = json
        .trim()
        .trim_start_matches('{')
        .trim_end_matches('}')
        .trim();
    if trimmed.is_empty() {
        return entries;
    }

    let mut in_quotes = false;
    let mut current = String::new();
    let mut pairs = Vec::new();

    for ch in trimmed.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                current.push(ch);
            }
            ',' if !in_quotes => {
                pairs.push(current.clone());
                current.clear();
            }
            c => current.push(c),
        }
    }
    if !current.trim().is_empty() {
        pairs.push(current);
    }

    for pair in pairs {
        if let Some((k, v)) = pair.split_once(':') {
            let key = k.trim().trim_matches('"');
            let val = v.trim().trim_matches('"');
            if !key.is_empty() {
                entries.push((key.to_string(), val.to_string()));
            }
        }
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_json_map_with_commas() {
        let json = r#"{"Accept":"text/html,application/xhtml+xml","User-Agent":"Mozilla/5.0, TulparEngine"}"#;
        let map = parse_simple_json_map(json);
        assert_eq!(map.len(), 2);
        assert_eq!(
            map[0],
            (
                "Accept".to_string(),
                "text/html,application/xhtml+xml".to_string()
            )
        );
        assert_eq!(
            map[1],
            (
                "User-Agent".to_string(),
                "Mozilla/5.0, TulparEngine".to_string()
            )
        );
    }

    #[test]
    fn test_webidl_type_conversions() {
        assert_eq!(WebIdl::to_string(&JsValue::from("hello")), "hello");
        assert_eq!(WebIdl::to_string(&JsValue::from(123)), "123");

        assert_eq!(WebIdl::to_number(&JsValue::from(42.0)).unwrap(), 42.0);
        assert_eq!(WebIdl::to_number(&JsValue::Null).unwrap(), 0.0);
        assert_eq!(WebIdl::to_number(&JsValue::from(true)).unwrap(), 1.0);
        assert_eq!(
            WebIdl::to_number(&JsValue::from("  123.5  ")).unwrap(),
            123.5
        );
        assert!(WebIdl::to_number(&JsValue::from("abc")).unwrap().is_nan());

        assert!(!WebIdl::to_boolean(&JsValue::Null));
        assert!(!WebIdl::to_boolean(&JsValue::Undefined));
        assert!(!WebIdl::to_boolean(&JsValue::from("")));
        assert!(WebIdl::to_boolean(&JsValue::from("non-empty")));
        assert!(WebIdl::to_boolean(&JsValue::from(1.0)));

        assert_eq!(WebIdl::to_uint32(&JsValue::from(42.9)).unwrap(), 42);
        assert_eq!(WebIdl::to_uint32(&JsValue::from(-1.0)).unwrap(), 0xFFFFFFFF);
    }
}
