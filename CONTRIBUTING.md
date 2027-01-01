# Contributing / Katkı

English or Turkish is fine in issues and pull requests. / Issue ve PR'larda Türkçe veya İngilizce yazabilirsin.

1. Fork the repository and create a branch. / Repoyu fork'la, bir dal aç.
2. Make one focused change and add a test for it. / Tek konuya odaklan, testini ekle.
3. Run the checks below. / Aşağıdaki kontrolleri çalıştır.
4. Open a pull request against `main`. / `main` dalına PR aç.

```sh
cd engine && cargo test && cd ..
cd converter && cargo test && cd ..
node designer/build.mjs
```

The engine tests need Arial, Arimo, Liberation Sans or DejaVu Sans installed. / Motor testleri için bu yazı tiplerinden biri kurulu olmalı.

**Never attach real reports or personal data.** `.frx` files often contain names, logos and connection strings; use made-up data. / **Gerçek rapor veya kişisel veri ekleme.** `.frx` dosyalarında ad, logo ve bağlantı bilgisi olabilir; uydurma veri kullan.

Do not copy code, icons or documentation from commercial reporting products. / Ticari raporlama ürünlerinden kod, ikon veya belge kopyalama.

Contributions are accepted under the [contributor terms](CONTRIBUTOR_TERMS.md): you keep your copyright, and the project owner may also license your contribution commercially. / Katkılar [katkı koşullarıyla](CONTRIBUTOR_TERMS.md) kabul edilir: telif hakkın sende kalır, proje sahibi katkını ticari olarak da lisanslayabilir.
