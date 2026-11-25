# Tulpar Engine — Tehdit Modeli ve Güvenlik Mimarisi (Threat Model & Security Architecture)

## 1. Varlıklar ve Güvenlik Hedefleri (Assets & Objectives)
1. **Kullanıcı Gizliliği (Confidentiality):** Çerezler, Web Storage (localStorage, sessionStorage), oturum anahtarları, gezinme geçmişi ve yerel kimlik bilgileri.
2. **Sistem ve Platform Bütünlüğü (Integrity):** Kullanıcının işletim sistemi dosyaları, yerel yürütülebilir dosyaları ve donanım kaynakları (kamera, mikrofon, ekran, pano).
3. **Cross-Origin İzolasyonu ve Site Isolation:** Farklı kökenlere (origin/site) ait verilerin yetkisiz okunmasının veya değiştirilmesinin katı bir şekilde engellenmesi (SOP).
4. **Hizmet Sürekliliği (Availability):** Parser rekürsiyon taşmaları (DoS), sonsuz döngüler, IPC sel baskınları ve bellek taşmalarının (OOM) önlenmesi.

---

## 2. Attack Surface Inventory ve Azaltma Matrisi (M008)

| Threat ID | Tehdit ve Saldırı Vektörü | Şiddet | Azaltma Stratejisi (Mitigation) | Doğrulayan Test | Durum |
|-----------|---------------------------|--------|---------------------------------|-----------------|-------|
| **TM-001** | Derin iç içe geçmiş HTML ile Parser Tükenmesi (OOM/Stack Overflow) | **High** | 512 derinlik sınırı ve token kota denetimi (`ExhaustionLimits`) | `test_resource_exhaustion_limits` | **Mitigated** |
| **TM-002** | PSL Atlama ve eTLD Supercookie Enjeksiyonu (`github.io`, `co.uk`) | **Critical** | WHATWG/Mozilla PSL kural motoru, fail-closed iki seviyeli sezgisel yaklaşım | `test_adversarial_origin_and_psl_site_isolation` | **Mitigated** |
| **TM-003** | HTTPS Üzerinde Güvensiz Mixed Content Yürütme (Man-in-the-Middle) | **High** | W3C Mixed Content spesifikasyonu: Bloklanabilir aktif içerik (script, fetch) koşulsuz reddedilir | `test_mixed_content_policy_blocking` | **Mitigated** |
| **TM-004** | Ele Geçirilmiş Renderer'ın IPC ile Yetkisiz Dosya/Soket Açması | **Critical** | Yetenek tabanlı IPC aracısı (`IpcSecurityValidator`): Renderer doğrudan OS dosya ve soket API'lerinden tamamen izoledir | `test_ipc_renderer_unauthorized_filesystem_access_rejected` | **Mitigated** |
| **TM-005** | Çapraz Köken Depolama / IPC Origin Spoofing | **Critical** | Katı köken bağlama: Gönderen renderer origin'i ile mesaj yükündeki origin uyuşmazlığı derhal reddedilir | `test_ipc_origin_spoofing_rejection_site_isolation` | **Mitigated** |
| **TM-006** | Hata/Kilitlenme Raporlarında Hassas Kimlik ve Yol Sızıntısı | **High** | `SensitiveDataRedactor`: Bearer/Basic tokenlar, çerezler, parola URL parametreleri ve yerel kullanıcı yolları anonimleştirilir | `test_sensitive_data_redactor` | **Mitigated** |
| **TM-007** | İzin Alınmadan Donanım/Sensör Erişimi (Kamera, Konum, Mikrofon) | **High** | W3C Permissions API yaşam döngüsü: Prompt/Grant/Deny/Remember durum makinesi ve oturum izolasyonu | `test_permission_lifecycle_prompt_grant_deny_and_persistence` | **Mitigated** |
| **TM-008** | İçerik Güvenlik İlkesi (CSP) Atlama | **High** | CSP Level 3 ayrıştırıcı ve değerlendirici: `default-src` yedeklemesi, `connect-src` ve `script-src` denetimi | `test_csp_policy_parsing_and_evaluation` | **Mitigated** |

---

## 3. Güven ve Yetki Sınırları (Trust Boundaries)

```mermaid
graph TD
    UI[Browser / UI Process - Trusted Coordinator] -->|Capability IPC Broker| Rend[Renderer Process - Strict Sandbox]
    UI -->|Mediation & Token| Net[Network Process - Semi-Trusted]
    UI -->|Partitioned Queries| Storage[Storage Process - SQLite Partitioned]
    Rend -.->|BLOCKED: Raw File Access| OS_FS[OS File System]
    Rend -.->|BLOCKED: Raw Socket| OS_NET[Raw Network Sockets]
```

1. **Renderer Süreci (Untrusted):** Doğrudan çekirdek veya işletim sistemi kaynaklarına (dosya sistemi, soket açma, süreç başlatma) erişemez. Her türlü kaynak erişimi Browser Process üzerindeki IPC Capability Broker tarafından doğrulanır.
2. **Site Isolation:** Her farklı schemeful site (`https://a.com` vs `https://b.com`) ayrı bir renderer sürecinde çalıştırılır. Bir renderer süreci ele geçirilse dahi, IPC mesajlarındaki sahte kökenler (origin spoofing) broker tarafından yakalanır ve reddedilir.
3. **Ağ Süreci (Network):** Renderer'lar adına HTTP/HTTPS bağlantılarını yürütür; ancak CSP ve Mixed Content ilkeleri gereği yasaklanmış uç noktalara istek göndermez.
4. **Depolama Süreci (Storage):** Yalnızca yetkili StoragePartitionKey ile eşleşen çerez ve yerel depolama verilerini döndürür.

---

## 4. Platform Bazlı OS Sandbox Stratejisi

Tulpar Engine'in platform bazlı sandbox stratejisi ve dürüst bildirim taahhüdü:
- **Windows:** Job Object kısıtlamaları (CPU, bellek, UI sınırlamaları) + Düşük Bütünlük Seviyeli (Low Integrity SID) Kısıtlanmış Belirteç (Restricted Token) ve modern AppContainer.
- **Linux:** Kullanıcı/PID/Ağ/Bağlama ad alanları (namespaces) + `seccomp-bpf` sistem çağrısı beyaz listesi (whitelist) ve Landlock LSM.
- **macOS:** App Sandbox (`sandbox_init` / Seatbelt kural profili).
- **Dürüstlük İlkesi (Honest Sandbox Reporting):** Geliştirme, birim testi veya OS sandbox'ın etkinleştirilemediği ortamlarda sistem sessizce "korumalı/sandboxed" iddiasında bulunmaz; `PlatformSandboxReport` nesnesi `is_sandboxed: false` ve `tier: Unconfined` olarak dürüst durumunu beyan eder.
