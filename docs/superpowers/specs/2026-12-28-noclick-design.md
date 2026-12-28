# Bağlantıları etkisizleştirme (1.5.0)

Durum: onaylandı (28 Aralık 2026).

## Amaç

İletideki bir bağlantıya yanlışlıkla ya da kanarak tıklamak sayfayı açmamalı. Bağlantı tıklanır, tarayıcı açılır, ama adresin içinde `noclick_` vardır ve sayfa yüklenmez. Gitmek isteyen adres çubuğundan `noclick_` yazısını siler.

| İletideki | Tarayıcıda açılan |
|---|---|
| `https://portal.ornek.com.tr/sayfa?id=1` | `https://portal.ornek.com.noclick_tr/sayfa?id=1` |
| `http://10.0.0.5/giris` | `http://10.0.0.noclick_5/giris` |

## Kurallar

- `noclick_`, alan adının son parçasının önüne girer. Adresin gerisi (port, yol, sorgu) aynı kalır; yalnız `https` için zaten varsayılan olan `:443` düşer.
- İleti metnindeki bütün `http` ve `https` bağlantılarında geçerlidir; gönderene ve alan adına bakılmaz. Etkinlik açıklamaları da aynı çerçevede gösterildiği için dahildir.
- `mailto:` bağlantıları ve "Toplantıya katıl" düğmesi değişmez.
- Yalnız gösterilen kopya değişir. Exchange'deki ileti, yanıt ve iletme özgün bağlantılarla kalır.
- Okunamayan bir web adresi (IPv6, bozuk yazım) hiç açılmaz.

## Ayar

Ayarlar › Posta › Okuma: "Bağlantıları etkisizleştir". Kapalı gelir.

## Yaklaşımlar

- **Gövde hazırlanırken (seçilen):** `message_html::prepare` son adımda adresleri değiştirir.
- **Tıklanınca:** Dioxus `http` adreslerini uygulamaya sormadan tarayıcıya verir; kütüphaneyi yamalamak gerekirdi.
- **Açmadan önce sormak:** kullanıcı istemedi.

## Kapsam dışı

Güvenilen adresler listesi, adresin zararlı olup olmadığını anlamak, iletirken etkisizleştirmek.
