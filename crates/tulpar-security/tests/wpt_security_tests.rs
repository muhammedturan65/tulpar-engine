use tulpar_security::{
    AttackSurfaceInventory, ContentSecurityPolicy, CspDirective, ExhaustionLimits, IpcMessage,
    IpcPayload, IpcSecurityValidator, IpcSecurityViolation, MixedContentChecker,
    MixedContentDecision, MixedContentType, Origin, PermissionDescriptor, PermissionManager,
    PermissionPromptDecision, PermissionState, PermissionType, PlatformSandboxReport, ProcessRole,
    ProcessSandboxPolicy, ProcessSandboxedRole, PublicSuffixList, RiskSeverity, SandboxTier,
    SensitiveDataRedactor,
};

#[test]
fn test_threat_model_inventory_critical_and_high_mitigations() {
    let inventory = AttackSurfaceInventory::current_inventory();
    assert!(
        inventory.are_all_critical_and_high_mitigated(),
        "All Critical and High severity risks in Threat Model inventory must be mitigated"
    );

    let critical_count = inventory
        .threats
        .iter()
        .filter(|t| t.severity == RiskSeverity::Critical)
        .count();
    assert!(
        critical_count >= 3,
        "Expected at least 3 critical threat mitigations documented"
    );
}

#[test]
fn test_adversarial_origin_and_psl_site_isolation() {
    let psl = PublicSuffixList::new_builtin();
    let github_suffix = psl.find_public_suffix("attacker.github.io");
    assert_eq!(github_suffix, Some("github.io"));

    // Schemeful site calculation must isolate separate github.io tenants
    let site_attacker = tulpar_security::get_schemeful_site(&psl, "https", "attacker.github.io");
    let site_victim = tulpar_security::get_schemeful_site(&psl, "https", "victim.github.io");
    assert_ne!(
        site_attacker, site_victim,
        "Tenant subdomains on private PSL suffixes must be isolated into distinct sites"
    );
    assert_eq!(site_attacker, "https://attacker.github.io");
    assert_eq!(site_victim, "https://victim.github.io");

    // Standard eTLD (co.uk)
    let site_bank = tulpar_security::get_schemeful_site(&psl, "https", "secure.bank.co.uk");
    assert_eq!(site_bank, "https://bank.co.uk");
}

#[test]
fn test_permission_lifecycle_prompt_grant_deny_and_persistence() {
    let mut manager = PermissionManager::new();

    let desc_geo = PermissionDescriptor {
        permission: PermissionType::Geolocation,
        origin: "https://example.com".to_string(),
        top_level_origin: None,
    };

    // 1. Initial query is Prompt
    assert_eq!(manager.query(&desc_geo), PermissionState::Prompt);

    // 2. Allow this session
    let state = manager.handle_decision(
        desc_geo.clone(),
        PermissionPromptDecision::AllowThisSession,
        1700000000,
    );
    assert_eq!(state, PermissionState::Granted);
    assert_eq!(manager.query(&desc_geo), PermissionState::Granted);

    // 3. Clear session -> reverts back to Prompt
    manager.clear_session_permissions();
    assert_eq!(manager.query(&desc_geo), PermissionState::Prompt);

    // 4. Allow always -> persistent
    manager.handle_decision(
        desc_geo.clone(),
        PermissionPromptDecision::AllowAlways,
        1700000050,
    );
    assert_eq!(manager.query(&desc_geo), PermissionState::Granted);

    // Session clear should NOT affect persistent grants
    manager.clear_session_permissions();
    assert_eq!(manager.query(&desc_geo), PermissionState::Granted);

    // 5. Serialize and reload from JSON
    let json = manager.to_json().expect("Serialization must succeed");
    let loaded = PermissionManager::from_json(&json).expect("Deserialization must succeed");
    assert_eq!(loaded.query(&desc_geo), PermissionState::Granted);

    // 6. Deny always
    manager.handle_decision(
        desc_geo.clone(),
        PermissionPromptDecision::DenyAlways,
        1700000100,
    );
    assert_eq!(manager.query(&desc_geo), PermissionState::Denied);

    // 7. Revoke -> back to Prompt
    let revoked = manager.revoke(&desc_geo);
    assert!(revoked);
    assert_eq!(manager.query(&desc_geo), PermissionState::Prompt);
}

#[test]
fn test_ipc_renderer_unauthorized_filesystem_access_rejected() {
    let validator = IpcSecurityValidator::new();

    let hostile_msg = IpcMessage {
        message_id: 1,
        sender: ProcessRole::Renderer {
            process_id: 1042,
            origin: "https://untrusted-site.com".to_string(),
        },
        target: ProcessRole::Browser,
        capability_token: None,
        payload: IpcPayload::OpenFileRequest {
            path: "C:\\Windows\\System32\\cmd.exe".to_string(),
            write: false,
        },
    };

    let result = validator.validate_message(&hostile_msg);
    assert_eq!(
        result,
        Err(IpcSecurityViolation::UnauthorizedFileSystemAccess),
        "Renderer must NEVER be allowed direct OS file open access via IPC"
    );
}

#[test]
fn test_ipc_renderer_unauthorized_raw_socket_access_rejected() {
    let validator = IpcSecurityValidator::new();

    let hostile_msg = IpcMessage {
        message_id: 2,
        sender: ProcessRole::Renderer {
            process_id: 1042,
            origin: "https://untrusted-site.com".to_string(),
        },
        target: ProcessRole::Network,
        capability_token: None,
        payload: IpcPayload::RawSocketConnect {
            host: "192.168.1.1".to_string(),
            port: 22,
        },
    };

    let result = validator.validate_message(&hostile_msg);
    assert_eq!(
        result,
        Err(IpcSecurityViolation::UnauthorizedRawSocketAccess),
        "Renderer must NEVER be allowed direct raw socket creation via IPC"
    );
}

#[test]
fn test_ipc_renderer_privilege_escalation_rejected() {
    let validator = IpcSecurityValidator::new();

    let hostile_msg = IpcMessage {
        message_id: 3,
        sender: ProcessRole::Renderer {
            process_id: 1042,
            origin: "https://untrusted-site.com".to_string(),
        },
        target: ProcessRole::Browser,
        capability_token: None,
        payload: IpcPayload::SpawnProcess {
            command: "calc.exe".to_string(),
        },
    };

    let result = validator.validate_message(&hostile_msg);
    assert_eq!(
        result,
        Err(IpcSecurityViolation::PrivilegeEscalationAttempt),
        "Renderer process spawning attempt must be rejected as privilege escalation"
    );
}

#[test]
fn test_ipc_origin_spoofing_rejection_site_isolation() {
    let validator = IpcSecurityValidator::new();

    // Renderer assigned to site A tries to issue a Fetch for site B's cookies or storage
    let spoofed_msg = IpcMessage {
        message_id: 4,
        sender: ProcessRole::Renderer {
            process_id: 1042,
            origin: "https://site-a.com".to_string(),
        },
        target: ProcessRole::Storage,
        capability_token: None,
        payload: IpcPayload::StorageAccess {
            key: "auth_token".to_string(),
            value: None,
            is_write: false,
            origin: "https://bank-site-b.com".to_string(),
        },
    };

    let result = validator.validate_message(&spoofed_msg);
    match result {
        Err(IpcSecurityViolation::OriginSpoofingDetected { expected, actual }) => {
            assert_eq!(expected, "https://site-a.com");
            assert_eq!(actual, "https://bank-site-b.com");
        }
        other => panic!("Expected OriginSpoofingDetected, got {:?}", other),
    }
}

#[test]
fn test_ipc_malformed_payload_fuzzing() {
    let validator = IpcSecurityValidator::new();

    // 1. Invalid JSON byte junk
    let junk = b"\x00\xff\xfe\x01\x02MALFORMED_HEADER{\x99\x88";
    assert!(validator.parse_and_validate_raw(junk).is_err());

    // 2. Oversized payload > 16MB
    let huge_junk = vec![b'A'; 17 * 1024 * 1024];
    let err = validator.parse_and_validate_raw(&huge_junk);
    assert!(err.is_err());
    assert!(err.unwrap_err().contains("exceeds maximum allowed"));
}

#[test]
fn test_csp_policy_parsing_and_evaluation() {
    let header = "default-src 'self'; script-src https://trusted.cdn.com 'unsafe-inline'; connect-src 'self' https://api.example.com; img-src *; font-src 'none'";
    let csp = ContentSecurityPolicy::parse(header);

    let doc_origin = Origin::Tuple {
        scheme: "https".to_string(),
        host: "app.example.com".to_string(),
        port: 443,
    };

    // 1. Script-src check
    assert!(csp.is_allowed(
        CspDirective::ScriptSrc,
        "https://trusted.cdn.com/bundle.js",
        &doc_origin
    ));
    assert!(!csp.is_allowed(
        CspDirective::ScriptSrc,
        "https://evil-hacker.com/malware.js",
        &doc_origin
    ));

    // 2. Connect-src check
    assert!(csp.is_allowed(
        CspDirective::ConnectSrc,
        "https://app.example.com/api/data",
        &doc_origin
    ));
    assert!(csp.is_allowed(
        CspDirective::ConnectSrc,
        "https://api.example.com/v1/user",
        &doc_origin
    ));
    assert!(!csp.is_allowed(
        CspDirective::ConnectSrc,
        "https://untrusted-api.com/telemetry",
        &doc_origin
    ));

    // 3. Img-src wildcard check
    assert!(csp.is_allowed(
        CspDirective::ImgSrc,
        "https://anywhere.org/photo.png",
        &doc_origin
    ));

    // 4. Font-src none check
    assert!(!csp.is_allowed(
        CspDirective::FontSrc,
        "https://app.example.com/font.woff2",
        &doc_origin
    ));

    // 5. Fallback to default-src ('self') for unlisted directive StyleSrc
    assert!(csp.is_allowed(
        CspDirective::StyleSrc,
        "https://app.example.com/style.css",
        &doc_origin
    ));
    assert!(!csp.is_allowed(
        CspDirective::StyleSrc,
        "https://external-themes.com/style.css",
        &doc_origin
    ));
}

#[test]
fn test_mixed_content_policy_blocking() {
    let secure_origin = Origin::Tuple {
        scheme: "https".to_string(),
        host: "secure.bank.com".to_string(),
        port: 443,
    };

    // 1. Active mixed content (Blockable: script, fetch, xhr) over HTTP must be blocked
    let dec_active = MixedContentChecker::evaluate(
        &secure_origin,
        "http://insecure.cdn.com/script.js",
        MixedContentType::Blockable,
    );
    assert_eq!(dec_active, MixedContentDecision::BlockedActiveMixedContent);

    // 2. Passive mixed content (OptionallyBlockable: image) generates warning
    let dec_passive = MixedContentChecker::evaluate(
        &secure_origin,
        "http://insecure.cdn.com/image.png",
        MixedContentType::OptionallyBlockable,
    );
    assert_eq!(dec_passive, MixedContentDecision::WarnPassiveMixedContent);

    // 3. Secure subresource is fully allowed
    let dec_secure = MixedContentChecker::evaluate(
        &secure_origin,
        "https://secure.cdn.com/script.js",
        MixedContentType::Blockable,
    );
    assert_eq!(dec_secure, MixedContentDecision::Allowed);

    // 4. Insecure top-level document does not trigger mixed content
    let insecure_origin = Origin::Tuple {
        scheme: "http".to_string(),
        host: "insecure.site.com".to_string(),
        port: 80,
    };
    let dec_plain = MixedContentChecker::evaluate(
        &insecure_origin,
        "http://another.site.com/script.js",
        MixedContentType::Blockable,
    );
    assert_eq!(dec_plain, MixedContentDecision::Allowed);
}

#[test]
fn test_sensitive_data_redactor() {
    let raw_trace = r#"
        Crash in FetchWorker:
        Authorization: Bearer secret_access_token_987654321
        Set-Cookie: session_id=sess_abcdef_12345; Secure; HttpOnly
        Request URL: https://api.bank.com/transfer?password=MySecretPassword123&token=abcde&user=ahmet
        Failed to open C:\Users\JohnDoe\tulpar\storage.db or /home/johndoe/.config/tulpar
        -----BEGIN PRIVATE KEY-----
        MIIEvgIBADANBgkqhkiG9w0BAQEFAASCBKgwggSkAgEAAoIBAQC6XYZ
        -----END PRIVATE KEY-----
    "#;

    let redacted = SensitiveDataRedactor::redact_text(raw_trace);

    // Sensitive tokens and passwords must NOT be in the redacted string
    assert!(!redacted.contains("secret_access_token_987654321"));
    assert!(!redacted.contains("sess_abcdef_12345"));
    assert!(!redacted.contains("MySecretPassword123"));
    assert!(!redacted.contains("JohnDoe"));
    assert!(!redacted.contains("johndoe"));
    assert!(!redacted.contains("MIIEvgIBADANBgkqhkiG9w0BAQEFAASCBKgwggSkAgEAAoIBAQC6XYZ"));

    // Redaction tokens must be present
    assert!(redacted.contains("[REDACTED]"));
    assert!(redacted.contains("C:\\Users\\[LOCAL_USER]\\"));
    assert!(redacted.contains("/home/[LOCAL_USER]/"));
    assert!(redacted.contains("[REDACTED_PRIVATE_KEY_BLOCK]"));
}

#[test]
fn test_sandbox_honest_reporting_and_platform_capabilities() {
    // 1. In unconfined mode, is_sandboxed MUST be false and report must be honest
    let unconfined_report = PlatformSandboxReport::probe(SandboxTier::Unconfined);
    assert!(
        !unconfined_report.is_sandboxed,
        "Unconfined tier must not report sandboxed=true"
    );
    assert!(
        unconfined_report.is_honest(),
        "Report must be honest and not claim sandbox when unconfined"
    );
    assert!(
        !unconfined_report.missing_protections.is_empty(),
        "Unconfined tier must explicitly list missing protections"
    );

    // 2. In OsKernelRestricted mode, is_sandboxed is true and restrictions are listed
    let restricted_report = PlatformSandboxReport::probe(SandboxTier::OsKernelRestricted);
    assert!(restricted_report.is_sandboxed);
    assert!(restricted_report.is_honest());
    assert!(!restricted_report.active_restrictions.is_empty());

    // 3. Process policy verification: Renderer cannot access raw sockets or unmediated files
    let renderer_policy = ProcessSandboxPolicy::for_role(ProcessSandboxedRole::Renderer);
    assert!(!renderer_policy.allow_raw_sockets);
    assert!(!renderer_policy.allow_unmediated_file_read);
    assert!(!renderer_policy.allow_unmediated_file_write);
    assert!(!renderer_policy.allow_device_access);
    assert!(!renderer_policy.allow_child_process_spawn);
    assert_eq!(renderer_policy.memory_limit_bytes, Some(1024 * 1024 * 1024));
}

#[test]
fn test_resource_exhaustion_limits() {
    let limits = ExhaustionLimits::default();

    // DOM depth limit
    assert!(limits.check_dom_depth(100).is_ok());
    assert!(limits.check_dom_depth(512).is_ok());
    assert!(limits.check_dom_depth(513).is_err());

    // Payload size limit
    assert!(limits.check_payload_size(1024).is_ok());
    assert!(limits.check_payload_size(16 * 1024 * 1024).is_ok());
    assert!(limits.check_payload_size(16 * 1024 * 1024 + 1).is_err());
}
