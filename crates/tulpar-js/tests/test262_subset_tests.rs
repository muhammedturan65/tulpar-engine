//! Selected ECMAScript Language Conformance Tests based on Test262 standard subset.

use tulpar_js::{BoaRuntimeAdapter, JsRuntime};

#[test]
fn test262_lexical_scoping_let_and_const() {
    let mut adapter = BoaRuntimeAdapter::new();
    let script = r#"
        let x = 10;
        {
            let x = 20;
            const y = 30;
        }
        x;
    "#;
    let res = adapter.execute_script(script).unwrap();
    assert_eq!(res.as_number(), Some(10.0));
}

#[test]
fn test262_closures_and_higher_order_functions() {
    let mut adapter = BoaRuntimeAdapter::new();
    let script = r#"
        function makeAdder(x) {
            return function(y) {
                return x + y;
            };
        }
        const addFive = makeAdder(5);
        addFive(37);
    "#;
    let res = adapter.execute_script(script).unwrap();
    assert_eq!(res.as_number(), Some(42.0));
}

#[test]
fn test262_array_higher_order_methods() {
    let mut adapter = BoaRuntimeAdapter::new();
    let script = r#"
        const numbers = [1, 2, 3, 4, 5];
        const sum = numbers
            .filter(n => n % 2 !== 0)
            .map(n => n * 10)
            .reduce((acc, curr) => acc + curr, 0);
        sum;
    "#;
    let res = adapter.execute_script(script).unwrap();
    assert_eq!(res.as_number(), Some(90.0)); // (1 + 3 + 5) * 10 = 90
}

#[test]
fn test262_classes_and_prototype_inheritance() {
    let mut adapter = BoaRuntimeAdapter::new();
    let script = r#"
        class Animal {
            constructor(name) {
                this.name = name;
            }
            speak() {
                return this.name + " speaks.";
            }
        }
        class Dog extends Animal {
            speak() {
                return this.name + " barks.";
            }
        }
        const d = new Dog("Tulpar");
        d.speak();
    "#;
    let res = adapter.execute_script(script).unwrap();
    assert_eq!(res.as_string(), Some("Tulpar barks."));
}

#[test]
fn test262_object_destructuring_and_spread() {
    let mut adapter = BoaRuntimeAdapter::new();
    let script = r#"
        const base = { a: 1, b: 2 };
        const extended = { ...base, c: 3 };
        const { a, b, c } = extended;
        a + b + c;
    "#;
    let res = adapter.execute_script(script).unwrap();
    assert_eq!(res.as_number(), Some(6.0));
}

#[test]
fn test262_promises_and_async_chains() {
    let mut adapter = BoaRuntimeAdapter::new();
    let script = r#"
        var accumulator = 0;
        Promise.resolve(10)
            .then(v => v * 2)
            .then(v => { accumulator = v; });
    "#;
    adapter.execute_script(script).unwrap();
    adapter.run_jobs().unwrap();

    let res = adapter.execute_script("accumulator").unwrap();
    assert_eq!(res.as_number(), Some(20.0));
}

#[test]
fn test262_error_handling_try_catch_finally() {
    let mut adapter = BoaRuntimeAdapter::new();
    let script = r#"
        var trace = [];
        try {
            trace.push("try");
            throw new Error("Boom");
        } catch (e) {
            trace.push("catch:" + e.message);
        } finally {
            trace.push("finally");
        }
        trace.join(";");
    "#;
    let res = adapter.execute_script(script).unwrap();
    assert_eq!(res.as_string(), Some("try;catch:Boom;finally"));
}

#[test]
fn test262_instruction_limit_guard() {
    let mut adapter = BoaRuntimeAdapter::new();
    adapter.set_instruction_limit(Some(5));
    for _ in 0..5 {
        assert!(adapter.execute_script("1 + 1").is_ok());
    }
    // 6th instruction should exceed limit
    let err = adapter.execute_script("1 + 1").unwrap_err();
    assert_eq!(err.name, "RangeError");
    assert!(err.message.contains("limit exceeded"));
}

#[test]
fn test262_infinite_loop_protection() {
    let mut adapter = BoaRuntimeAdapter::new();
    adapter.set_instruction_limit(Some(100));
    let err = adapter.execute_script("while (true) {}").unwrap_err();
    assert_eq!(err.name, "RangeError");
    assert!(
        err.message.contains("Runtime limit exceeded") || err.message.contains("Loop iteration")
    );
}
