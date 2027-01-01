# Siteyi yayınlama / Hosting the site

1. `main` dalına giren ve testleri geçen ürün değişikliği GitHub'da yeni sürüm olur (`.github/workflows/test.yml`).
2. Sunucudaki `rapido-update` beş dakikada bir son sürüme bakar, arşivi doğrular ve siteyi değiştirir. Site açılmazsa önceki sürüme döner.

GitHub sunucuya bağlanmaz; sunucu anahtarı GitHub'da tutulmaz.

Yeni Debian sunucuda bu klasörü kopyalayıp root olarak `bash install.sh` çalıştır. HTTPS'i öndeki proxy sağlamalıdır.

- Hemen güncelle: `systemctl start rapido-update`
- Kayıtlar: `journalctl -u rapido-update`
- Hatalı sürümü geri al: GitHub'da o sürümü sil; sunucu bir önceki sürüme döner.
- Ara (`minor`) veya ana (`major`) sürüm: GitHub → Actions → Test and release → Run workflow.
