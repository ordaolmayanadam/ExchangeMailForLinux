# Panel aracı: saat, takvim ve etkinlikler

Postacı Takvimi, KDE Plasma 6'nın paneline eklenen bir araçtır: saat ve tarih, tıklayınca ay takvimi ve seçili günün etkinlikleri. Dijital saatin yerine konabilir. Etkinlikler açık olan Postacı'dan gelir.

## Kurmak ve açmak

1. RPM ve deb aracı kendileri kurar. AppImage kullananlar sürüm sayfasındaki `Postaci-Takvim-<sürüm>.plasmoid` dosyasını kurar: `kpackagetool6 -t Plasma/Applet -i Postaci-Takvim-1.2.2.plasmoid` (yenilerken `-i` yerine `-u`).
2. Paneldeki saate sağ tıklayıp Alternatifleri Göster'den Postacı Takvimi seçilir ya da panele Araç Ekle ile konur.
3. Etkinlikler için Postacı'da Ayarlar › Takvim › **Panelde göster** açılır. Kapalı gelir; oturum kapatılınca ya da başka hesapla girilince yeniden kapanır.

Yeni sürüm kurulduğunda Plasma eskisini bellekte tutar; oturumu kapatıp açmak ya da `systemctl --user restart plasma-plasmashell` yenisini yükler.

## Ne gösterir

- **Panelde:** saat, tarih ve başlamasına az kala (kendiliğinden 30 dakika) sıradaki toplantı. Başlık ekran paylaşırken de görünür; aracın ayarından yalnız saat gösterilebilir ya da kapatılabilir.
- **Pencerede:** ay, etkinliği olan günlerde renkli noktalar, seçili günün etkinlikleri. Dolu şerit kesin, çerçeveli şerit belirsiz ya da "boş" görünen etkinliktir. İptal edilen ve reddedilen toplantılar gösterilmez.
- **Özel etkinlikler** yalnız "Özel etkinlik" ve saatiyle görünür.
- **Tatiller ve özel günler** Plasma'nın tatil eklentisinden, dijital saatte seçili bölgelerle gelir ve gri noktayla gösterilir; adları seçili günün tarihinin altında küçük bir nottur, tıklanmaz. Adlar sistemin dilindedir. Plasma resmî tatili "Dünya … Günü"nden ayırmadığı için araç da ayırmaz.
- **Tıklamak** etkinliği Postacı'da açar; güne çift tıklamak o günü açar.
- **Klavye:** oklar gün, PageUp ve PageDown ay (Shift ile yıl), Home bugün, Enter günü Postacı'da açar.

Postacı kapalıyken araç saat ve takvim olarak çalışır.

## Sınırlar

- Plasma 5'te (Debian 12, Ubuntu 24.04) çalışmaz.
- Başka saat dilimleri, etkinlik eklemek ve Katıl düğmesi yoktur; toplantı bağlantısının parolası araca verilmez, Katıl Postacı'dadır.
- Araç diske ve günlüğe etkinlik yazmaz, ağa çıkmaz. İzin açıkken aynı oturumda çalışan başka programlar da etkinliklerin başlığını, saatini ve yerini okuyabilir.
- Metinleri, tarihlerin yazıldığı dildedir (Türkçe ya da İngilizce).

## Geliştirmek

`plasma/package` aracın kendisidir. Kararlar `contents/code/*.mjs` dosyalarında, QML'den ve D-Bus'tan bağımsızdır.

```bash
plasma/tests/run.sh                                   # mantık, Node ile
dbus-run-session -- plasma/tests/window.sh            # gerçek Plasma'da, sahte Postacı'ya karşı; ekran ister
POSTACI=$PWD/target/release/postaci dbus-run-session -- plasma/tests/window.sh   # demo'ya karşı
packaging/plasma/build.sh                             # .plasmoid dosyası
```

Veriyolunda araç yalnız `PanelAllowed`, `ListEvents`, `ShowEvent`, `ShowDay` ve `Changed` kullanır ([ajanlar.md](ajanlar.md), "Nasıl çalışır").
