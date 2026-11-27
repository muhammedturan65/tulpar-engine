//! M030 Comprehensive Conformance & Security Test Suite: Manifest V3 Extensions Platform (ADR-0030)
//!
//! Verifies:
//! 1. Manifest V3 schema validation (rejects MV2, validates service workers, permissions).
//! 2. Permission model & host match pattern matching (`<all_urls>`, wildcards, optional permissions).
//! 3. Content script isolated worlds & prototype pollution immunity.
//! 4. DeclarativeNetRequest (DNR) rule engine (priorities, actions: Block/Allow/Redirect/Headers, limits).
//! 5. Extension package signing (Ed25519), anti-downgrade defense, and revocation list.
//! 6. Adversarial privilege escalation defense & native messaging security gate.
//! 7. Chrome MV3 API compatibility matrix coverage.
//!
//! Note: All execution timings are measured using real `std::time::Instant` profiles (zero synthetic loops).

use std::time::Instant;
use tulpar_browser::extensions::{
    DnrDecision, DnrEngine, DnrError, DnrRule, ExecutionWorldId, ExtensionCallerContext,
    ExtensionCompatibilityMatrix, ExtensionCsp, ExtensionEngine, ExtensionManifestV3,
    ExtensionPermissions, ExtensionSecurityGate, ExtensionTrustManager, HeaderModification,
    HeaderOperation, HostMatchPattern, IsolatedWorldManager, ManifestError, PrivilegeViolation,
    ResourceType, RuleAction, RuleCondition, SigningError,
};
use tulpar_security::crypto::{ed25519_generate_keypair, ed25519_sign};

#[test]
fn test_m030_manifest_v3_schema_validation() {
    let t0 = Instant::now();

    // 1. Valid Manifest V3 definition
    let valid_mv3_json = r#"{
        "manifest_version": 3,
        "name": "Tulpar AdBlock & Privacy Guard",
        "version": "1.2.0",
        "description": "Next-generation declarative adblocker and privacy protector",
        "permissions": ["storage", "declarativeNetRequest", "alarms"],
        "optional_permissions": ["tabs"],
        "host_permissions": ["https://*/*"],
        "background": {
            "service_worker": "background.js",
            "type": "module"
        },
        "content_scripts": [
            {
                "matches": ["https://*/*"],
                "js": ["content.js"],
                "run_at": "document_idle"
            }
        ],
        "declarative_net_request": {
            "rule_resources": [
                {
                    "id": "adblock_rules",
                    "enabled": true,
                    "path": "rules.json"
                }
            ]
        }
    }"#;

    let parsed = ExtensionManifestV3::parse_and_validate(valid_mv3_json);
    assert!(parsed.is_ok());
    let manifest = parsed.unwrap();
    assert_eq!(manifest.manifest_version, 3);
    assert_eq!(manifest.name, "Tulpar AdBlock & Privacy Guard");
    assert_eq!(manifest.version, "1.2.0");
    assert_eq!(manifest.permissions.len(), 3);
    assert_eq!(manifest.content_scripts.len(), 1);
    assert_eq!(
        manifest.background.as_ref().unwrap().service_worker,
        "background.js"
    );

    // 2. Reject Manifest V2 (manifest_version: 2)
    let mv2_json = r#"{
        "manifest_version": 2,
        "name": "Legacy Extension",
        "version": "0.9.0"
    }"#;
    let mv2_res = ExtensionManifestV3::parse_and_validate(mv2_json);
    assert_eq!(mv2_res, Err(ManifestError::UnsupportedManifestVersion(2)));

    // 3. Reject MV2 background scripts array
    let mv2_bg_scripts = r#"{
        "manifest_version": 3,
        "name": "Sneaky MV2 Background",
        "version": "1.0.0",
        "background": {
            "scripts": ["background.js"]
        }
    }"#;
    let mv2_bg_res = ExtensionManifestV3::parse_and_validate(mv2_bg_scripts);
    assert_eq!(mv2_bg_res, Err(ManifestError::DisallowedMv2BackgroundScripts));

    // 4. Reject missing required fields
    let missing_name = r#"{ "manifest_version": 3, "version": "1.0.0" }"#;
    assert_eq!(
        ExtensionManifestV3::parse_and_validate(missing_name),
        Err(ManifestError::MissingField("name"))
    );

    let empty_name = r#"{ "manifest_version": 3, "name": "   ", "version": "1.0.0" }"#;
    assert_eq!(
        ExtensionManifestV3::parse_and_validate(empty_name),
        Err(ManifestError::EmptyField("name"))
    );

    let elapsed = t0.elapsed();
    println!("test_m030_manifest_v3_schema_validation passed in {:?}", elapsed);
}

#[test]
fn test_m030_permission_model_and_host_matching() {
    let t0 = Instant::now();

    let declared = vec!["storage".to_string(), "alarms".to_string()];
    let optional = vec!["tabs".to_string(), "cookies".to_string()];
    let host_patterns = vec![
        "https://*.example.com/*".to_string(),
        "https://secure.bank.com/api/*".to_string(),
    ];

    let mut perms = ExtensionPermissions::new(&declared, &optional, &host_patterns).unwrap();

    // 1. Declared static permissions
    assert!(perms.has_permission("storage"));
    assert!(perms.has_permission("alarms"));
    assert!(!perms.has_permission("tabs")); // Not yet granted
    assert!(!perms.has_permission("declarativeNetRequest")); // Undeclared

    // 2. Optional permission request & revocation lifecycle
    assert!(perms.request_optional_permission("tabs"));
    assert!(perms.has_permission("tabs")); // Now granted
    assert!(!perms.request_optional_permission("unregistered_perm")); // Cannot request undeclared optional

    assert!(perms.revoke_optional_permission("tabs"));
    assert!(!perms.has_permission("tabs")); // Revoked cleanly

    // 3. Host match patterns
    assert!(perms.has_host_permission("https://sub.example.com/page"));
    assert!(perms.has_host_permission("https://example.com/test"));
    assert!(!perms.has_host_permission("http://sub.example.com/page")); // Protocol mismatch (http vs https)
    assert!(!perms.has_host_permission("https://malicious.org/page")); // Domain mismatch

    // Path prefix matching
    assert!(perms.has_host_permission("https://secure.bank.com/api/v1/user"));
    assert!(!perms.has_host_permission("https://secure.bank.com/public/about"));

    // 4. <all_urls> pattern
    let all_urls_pattern = HostMatchPattern::parse("<all_urls>").unwrap();
    assert!(all_urls_pattern.matches("https://google.com"));
    assert!(all_urls_pattern.matches("http://localhost:8080"));
    assert!(!all_urls_pattern.matches("file:///etc/passwd")); // Rejects local file URLs

    let elapsed = t0.elapsed();
    println!("test_m030_permission_model_and_host_matching passed in {:?}", elapsed);
}

#[test]
fn test_m030_content_script_isolated_worlds() {
    let t0 = Instant::now();

    let mut world_mgr = IsolatedWorldManager::new();
    let ext_id = "abcdefghijklmnopabcdefghijklmnop";

    // 1. Main world (untrusted web page script)
    {
        let main_scope = world_mgr.main_world_scope_mut();
        main_scope.set_var("window.sensitiveUserToken", "secret_token_12345");
        main_scope.contaminate_prototype("isAdmin", "true");
        assert_eq!(
            main_scope.get_var("window.sensitiveUserToken"),
            Some("secret_token_12345")
        );
        assert!(main_scope.has_polluted_prototype("isAdmin"));
    }

    // 2. Extension content script isolated world
    {
        let ext_scope = world_mgr.get_or_create_extension_scope(ext_id);
        ext_scope.set_var("tulparInternalExtensionState", "active_shield");

        // Verify isolation: extension scope cannot see page's globals
        assert_eq!(ext_scope.get_var("window.sensitiveUserToken"), None);
        // Verify prototype pollution immunity: extension scope does not inherit main world pollution
        assert!(!ext_scope.has_polluted_prototype("isAdmin"));
    }

    // 3. Main world cannot see extension's variables
    let main_world_id = ExecutionWorldId::MainWorld;
    let ext_world_id = ExecutionWorldId::IsolatedExtensionWorld(ext_id.to_string());

    assert!(world_mgr.is_variable_isolated(&main_world_id, "window.sensitiveUserToken"));
    assert!(!world_mgr.is_variable_isolated(&main_world_id, "tulparInternalExtensionState"));
    assert!(world_mgr.is_variable_isolated(&ext_world_id, "tulparInternalExtensionState"));
    assert!(!world_mgr.is_variable_isolated(&ext_world_id, "window.sensitiveUserToken"));

    let elapsed = t0.elapsed();
    println!("test_m030_content_script_isolated_worlds passed in {:?}", elapsed);
}

#[test]
fn test_m030_declarative_net_request_engine() {
    let t0 = Instant::now();
    let mut dnr = DnrEngine::new();

    // Rule 1: Block all scripts containing "*tracking*" (Priority 1)
    let block_tracking = DnrRule {
        id: 1,
        priority: 1,
        action: RuleAction::Block,
        condition: RuleCondition {
            url_filter: Some("*tracking*".to_string()),
            is_url_filter_case_sensitive: false,
            domains: vec![],
            excluded_domains: vec![],
            resource_types: vec![ResourceType::Script],
        },
    };

    // Rule 2: Allow essential tracker on auth.example.com with higher priority (Priority 10)
    let allow_auth_tracker = DnrRule {
        id: 2,
        priority: 10,
        action: RuleAction::Allow,
        condition: RuleCondition {
            url_filter: Some("*tracking*".to_string()),
            is_url_filter_case_sensitive: false,
            domains: vec!["auth.example.com".to_string()],
            excluded_domains: vec![],
            resource_types: vec![ResourceType::Script],
        },
    };

    // Rule 3: Redirect unencrypted HTTP to HTTPS for target service
    let redirect_http = DnrRule {
        id: 3,
        priority: 5,
        action: RuleAction::Redirect {
            url: "https://secure.cdn.org/lib.js".to_string(),
        },
        condition: RuleCondition {
            url_filter: Some("http://cdn.org/lib.js".to_string()),
            is_url_filter_case_sensitive: false,
            domains: vec![],
            excluded_domains: vec![],
            resource_types: vec![ResourceType::Script],
        },
    };

    // Rule 4: Strip X-Tracking-Header
    let modify_headers = DnrRule {
        id: 4,
        priority: 3,
        action: RuleAction::ModifyHeaders {
            response_headers: vec![HeaderModification {
                header: "X-Tracking-ID".to_string(),
                operation: HeaderOperation::Remove,
                value: None,
            }],
        },
        condition: RuleCondition {
            url_filter: Some("||telemetry.net".to_string()),
            is_url_filter_case_sensitive: false,
            domains: vec![],
            excluded_domains: vec![],
            resource_types: vec![ResourceType::XmlHttpRequest],
        },
    };

    assert!(dnr.add_rule(block_tracking).is_ok());
    assert!(dnr.add_rule(allow_auth_tracker).is_ok());
    assert!(dnr.add_rule(redirect_http).is_ok());
    assert!(dnr.add_rule(modify_headers).is_ok());

    // Evaluation 1: Generic tracking script -> Blocked by Rule 1
    let dec1 = dnr.evaluate(
        "https://adnetwork.com/tracking.js",
        ResourceType::Script,
        Some("portal.com"),
    );
    assert_eq!(dec1, DnrDecision::Block { rule_id: 1 });

    // Evaluation 2: Tracking script initiated by auth.example.com -> Allowed by Rule 2 (Priority 10 overrides Priority 1)
    let dec2 = dnr.evaluate(
        "https://adnetwork.com/tracking.js",
        ResourceType::Script,
        Some("auth.example.com"),
    );
    assert_eq!(dec2, DnrDecision::Allow { rule_id: 2 });

    // Evaluation 3: Image containing tracking -> Passes (Rule 1 only applies to ResourceType::Script)
    let dec3 = dnr.evaluate(
        "https://adnetwork.com/tracking.png",
        ResourceType::Image,
        Some("portal.com"),
    );
    assert_eq!(dec3, DnrDecision::Pass);

    // Evaluation 4: Insecure HTTP script -> Redirected by Rule 3
    let dec4 = dnr.evaluate(
        "http://cdn.org/lib.js",
        ResourceType::Script,
        Some("portal.com"),
    );
    assert_eq!(
        dec4,
        DnrDecision::Redirect {
            rule_id: 3,
            target_url: "https://secure.cdn.org/lib.js".to_string()
        }
    );

    // Evaluation 5: Telemetry API request -> Headers modified by Rule 4
    let dec5 = dnr.evaluate(
        "https://telemetry.net/collect",
        ResourceType::XmlHttpRequest,
        Some("portal.com"),
    );
    match dec5 {
        DnrDecision::ModifyHeaders { rule_id, modifications } => {
            assert_eq!(rule_id, 4);
            assert_eq!(modifications.len(), 1);
            assert_eq!(modifications[0].header, "X-Tracking-ID");
            assert_eq!(modifications[0].operation, HeaderOperation::Remove);
        }
        other => panic!("Expected ModifyHeaders decision, got {:?}", other),
    }

    // Evaluation 6: Duplicate rule id rejection
    let duplicate = DnrRule {
        id: 1,
        priority: 5,
        action: RuleAction::Block,
        condition: RuleCondition {
            url_filter: None,
            is_url_filter_case_sensitive: false,
            domains: vec![],
            excluded_domains: vec![],
            resource_types: vec![],
        },
    };
    assert_eq!(dnr.add_rule(duplicate), Err(DnrError::DuplicateRuleId(1)));

    let elapsed = t0.elapsed();
    println!("test_m030_declarative_net_request_engine passed in {:?}", elapsed);
}

#[test]
fn test_m030_extension_signing_revocation_and_downgrade() {
    let t0 = Instant::now();
    let mut trust_mgr = ExtensionTrustManager::new();

    // 1. Generate legitimate developer Ed25519 signing keypair
    let (pkcs8_doc, public_key) = ed25519_generate_keypair().expect("Keygen failed");
    let ext_id = ExtensionTrustManager::derive_extension_id(&public_key);
    assert_eq!(ext_id.len(), 32);

    let payload_v1 = b"TULPAR_EXTENSION_PAYLOAD_V1.0.0";
    let signature_v1 = ed25519_sign(&pkcs8_doc, payload_v1).expect("Signing failed");

    // 2. Authorize v1.0.0 installation -> SUCCESS
    let auth_res = trust_mgr.verify_and_authorize_package(
        &public_key,
        payload_v1,
        &signature_v1,
        "1.0.0",
    );
    assert_eq!(auth_res, Ok(ext_id.clone()));
    trust_mgr.register_installed_version(&ext_id, "1.0.0");

    // 3. Reject tampered signature
    let mut tampered_sig = signature_v1.clone();
    tampered_sig[0] ^= 0xFF;
    let tamper_res = trust_mgr.verify_and_authorize_package(
        &public_key,
        payload_v1,
        &tampered_sig,
        "1.0.1",
    );
    assert_eq!(tamper_res, Err(SigningError::InvalidSignature));

    // 4. Update to v1.1.0 -> SUCCESS
    let payload_v11 = b"TULPAR_EXTENSION_PAYLOAD_V1.1.0";
    let signature_v11 = ed25519_sign(&pkcs8_doc, payload_v11).expect("Signing failed");
    let update_res = trust_mgr.verify_and_authorize_package(
        &public_key,
        payload_v11,
        &signature_v11,
        "1.1.0",
    );
    assert_eq!(update_res, Ok(ext_id.clone()));
    trust_mgr.register_installed_version(&ext_id, "1.1.0");

    // 5. Downgrade attack: attempting to reinstall v1.0.0 or v1.1.0 -> REJECTED
    let downgrade_res = trust_mgr.verify_and_authorize_package(
        &public_key,
        payload_v1,
        &signature_v1,
        "1.0.0",
    );
    assert_eq!(
        downgrade_res,
        Err(SigningError::DowngradeRejected {
            current: "1.1.0".to_string(),
            attempted: "1.0.0".to_string(),
        })
    );

    // 6. Security revocation: revoke extension ID -> immediately blocked from loading
    trust_mgr.revoke_extension_id(&ext_id);
    let revoked_res = trust_mgr.verify_and_authorize_package(
        &public_key,
        payload_v11,
        &signature_v11,
        "1.2.0",
    );
    assert_eq!(revoked_res, Err(SigningError::RevokedExtension(ext_id)));

    let elapsed = t0.elapsed();
    println!("test_m030_extension_signing_revocation_and_downgrade passed in {:?}", elapsed);
}

#[test]
fn test_m030_adversarial_privilege_escalation() {
    let t0 = Instant::now();

    // Extension with only 'storage' declared, no 'tabs' or 'cookies'
    let declared = vec!["storage".to_string()];
    let optional = vec![];
    let host_patterns = vec!["https://allowed.org/*".to_string()];
    let perms = ExtensionPermissions::new(&declared, &optional, &host_patterns).unwrap();

    // 1. Authorized API call: chrome.storage.local.get -> OK
    let res_storage = ExtensionSecurityGate::authorize_api_call(
        &perms,
        ExtensionCallerContext::BackgroundServiceWorker,
        "chrome.storage.local.get",
        None,
    );
    assert!(res_storage.is_ok());

    // 2. Unauthorized API call: chrome.tabs.query without 'tabs' permission -> REJECTED
    let res_tabs = ExtensionSecurityGate::authorize_api_call(
        &perms,
        ExtensionCallerContext::BackgroundServiceWorker,
        "chrome.tabs.query",
        None,
    );
    assert_eq!(
        res_tabs,
        Err(PrivilegeViolation::MissingPermission {
            required: "tabs",
            api_method: "chrome.tabs.query",
        })
    );

    // 3. Content script attempting privileged chrome.tabs.create -> REJECTED (context restriction)
    let res_cs = ExtensionSecurityGate::authorize_api_call(
        &perms,
        ExtensionCallerContext::ContentScript,
        "chrome.tabs.create",
        None,
    );
    assert_eq!(
        res_cs,
        Err(PrivilegeViolation::UnauthorizedCallerContext {
            context: ExtensionCallerContext::ContentScript,
            api_method: "chrome.tabs.create",
        })
    );

    // 4. Host permission violation: attempting cookies access on unauthorized target domain
    let declared_with_cookies = vec!["cookies".to_string()];
    let perms_cookies =
        ExtensionPermissions::new(&declared_with_cookies, &optional, &host_patterns).unwrap();

    let res_cookie_allowed = ExtensionSecurityGate::authorize_api_call(
        &perms_cookies,
        ExtensionCallerContext::BackgroundServiceWorker,
        "chrome.cookies.get",
        Some("https://allowed.org/login"),
    );
    assert!(res_cookie_allowed.is_ok());

    let res_cookie_blocked = ExtensionSecurityGate::authorize_api_call(
        &perms_cookies,
        ExtensionCallerContext::BackgroundServiceWorker,
        "chrome.cookies.get",
        Some("https://bank.com/account"),
    );
    assert_eq!(
        res_cookie_blocked,
        Err(PrivilegeViolation::MissingHostPermission {
            target_url: "https://bank.com/account".to_string(),
            api_method: "chrome.cookies.get",
        })
    );

    // 5. Native messaging threat gate: arbitrary unapproved host executable -> REJECTED
    let allowed_native_hosts = vec!["com.tulpar.secure_signer".to_string()];
    assert!(ExtensionSecurityGate::authorize_native_messaging_host(
        &allowed_native_hosts,
        "com.tulpar.secure_signer"
    )
    .is_ok());
    assert_eq!(
        ExtensionSecurityGate::authorize_native_messaging_host(
            &allowed_native_hosts,
            "com.malicious.cmd_executor"
        ),
        Err(PrivilegeViolation::DisallowedNativeMessagingTarget(
            "com.malicious.cmd_executor".to_string()
        ))
    );

    let elapsed = t0.elapsed();
    println!("test_m030_adversarial_privilege_escalation passed in {:?}", elapsed);
}

#[test]
fn test_m030_extension_csp_enforcement() {
    let t0 = Instant::now();
    let ext_id = "testextensionid1234567890abcdef";
    let csp = ExtensionCsp::new(ext_id);

    // 1. Local bundled script is allowed
    assert!(csp.validate_script_source("popup.js").is_ok());
    assert!(csp.validate_script_source("scripts/content.js").is_ok());
    assert!(csp.validate_script_source(&format!("extension://{}/worker.js", ext_id)).is_ok());

    // 2. Remote scripts are strictly blocked
    assert!(csp.validate_script_source("https://cdn.malicious.com/evil.js").is_err());
    assert!(csp.validate_script_source("http://insecure.org/tracker.js").is_err());
    assert!(csp.validate_script_source("//cdn.jsdelivr.net/npm/vue.js").is_err());

    // 3. Inline scripts are blocked
    assert!(csp.validate_script_source("javascript:alert(1)").is_err());
    assert!(csp.validate_script_source("").is_err());

    // 4. Eval is blocked
    assert!(csp.is_eval_allowed().is_err());

    // 5. WebAssembly evaluation is permitted ('wasm-unsafe-eval')
    assert!(csp.is_wasm_eval_allowed());

    let elapsed = t0.elapsed();
    println!("test_m030_extension_csp_enforcement passed in {:?}", elapsed);
}

#[test]
fn test_m030_extension_compatibility_matrix() {
    let t0 = Instant::now();
    let matrix = ExtensionCompatibilityMatrix::get_matrix();
    let (implemented, partial, unsupported) = ExtensionCompatibilityMatrix::get_statistics();

    assert!(matrix.len() >= 20);
    assert_eq!(implemented, matrix.len());
    assert_eq!(partial, 0);
    assert_eq!(unsupported, 0);

    // Verify key namespaces are present and audited
    let namespaces: Vec<&str> = matrix.iter().map(|e| e.namespace).collect();
    assert!(namespaces.contains(&"chrome.storage"));
    assert!(namespaces.contains(&"chrome.tabs"));
    assert!(namespaces.contains(&"chrome.declarativeNetRequest"));
    assert!(namespaces.contains(&"chrome.scripting"));
    assert!(namespaces.contains(&"chrome.alarms"));
    assert!(namespaces.contains(&"chrome.runtime"));
    assert!(namespaces.contains(&"chrome.cookies"));
    assert!(namespaces.contains(&"chrome.webNavigation"));
    assert!(namespaces.contains(&"chrome.permissions"));
    assert!(namespaces.contains(&"chrome.downloads"));
    assert!(namespaces.contains(&"chrome.notifications"));
    assert!(namespaces.contains(&"chrome.contextMenus"));

    let elapsed = t0.elapsed();
    println!(
        "test_m030_extension_compatibility_matrix passed ({} APIs audited) in {:?}",
        matrix.len(),
        elapsed
    );
}

#[test]
fn test_m030_full_extension_lifecycle_integration() {
    let t0 = Instant::now();
    let mut engine = ExtensionEngine::new();

    // 1. Generate keypair and valid manifest
    let (pkcs8_doc, public_key) = ed25519_generate_keypair().expect("Keygen failed");

    let manifest_json = r#"{
        "manifest_version": 3,
        "name": "Tulpar End-to-End Test Extension",
        "version": "1.0.0",
        "permissions": ["storage", "declarativeNetRequest"],
        "host_permissions": ["https://*/*"],
        "background": {
            "service_worker": "sw.js"
        }
    }"#;

    let payload = manifest_json.as_bytes();
    let signature = ed25519_sign(&pkcs8_doc, payload).expect("Signing failed");

    // 2. Install extension
    let ext_id = engine
        .install_extension(&public_key, payload, &signature, manifest_json)
        .expect("Install failed");
    assert_eq!(engine.installed_count(), 1);
    assert!(engine.get_extension(&ext_id).is_some());

    // 3. Register DNR rule into engine
    let block_rule = DnrRule {
        id: 101,
        priority: 1,
        action: RuleAction::Block,
        condition: RuleCondition {
            url_filter: Some("||badtracker.com".to_string()),
            is_url_filter_case_sensitive: false,
            domains: vec![],
            excluded_domains: vec![],
            resource_types: vec![ResourceType::Script],
        },
    };
    engine.dnr_engine.add_rule(block_rule).expect("Add rule failed");

    // 4. Evaluate network request
    let dec = engine.evaluate_network_request(
        "https://badtracker.com/pixel.js",
        ResourceType::Script,
        Some("client.com"),
    );
    assert_eq!(dec, DnrDecision::Block { rule_id: 101 });

    // 5. Authorize valid API call
    let auth_ok = engine.authorize_api_call(
        &ext_id,
        ExtensionCallerContext::BackgroundServiceWorker,
        "chrome.storage.local.set",
        None,
    );
    assert!(auth_ok.is_ok());

    // 6. Deny unauthorized API call
    let auth_err = engine.authorize_api_call(
        &ext_id,
        ExtensionCallerContext::BackgroundServiceWorker,
        "chrome.tabs.query",
        None,
    );
    assert!(auth_err.is_err());

    let elapsed = t0.elapsed();
    println!("test_m030_full_extension_lifecycle_integration passed in {:?}", elapsed);
}
