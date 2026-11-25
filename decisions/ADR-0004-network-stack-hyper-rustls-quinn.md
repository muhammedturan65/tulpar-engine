# ADR-0004: Ağ ve Protokol Yığını: Hyper, Rustls ve Quinn

## Durum
Onaylandı

## Bağlam
Web motorunun network katmanı HTTP/1.1, HTTP/2, HTTP/3 ve güvenli TLS bağlantılarını yönetmelidir. OpenSSL gibi C kütüphaneleri güvenlik açığı geçmişi ve taşınabilirlik zorlukları taşırken, saf Rust alternatifleri modern web standartları için güvenli bir zemin sunar.

## Karar
1. HTTP/1.1 ve HTTP/2 istemci iletişimi için **`hyper`** kullanılacaktır.
2. TLS şifrelemesi ve sertifika doğrulaması için bellek güvenli **`rustls`** kullanılacaktır.
3. QUIC ve HTTP/3 protokolleri için **`quinn`** kullanılacaktır.
4. Sertifika doğrulaması varsayılan olarak kesinlikle zorunludur. Güvensiz (insecure) mod üretim derlemelerinde asla etkinleştirilemez.
5. Her protokol (HTTP/1.1, HTTP/2, HTTP/3) bağımsız yetenek matrisinde test edilerek doğrulanacaktır.

## Sonuçlar
- **Artılar:** Saf Rust ile bellek güvenliği, C/OpenSSL bağımlılığının ortadan kalkması, modern async (Tokio) uyumu.
- **Ödünleşimler:** `rustls` eski ve güvensiz şifreleme algoritmalarını desteklemez (bu bir güvenlik avantajıdır).
