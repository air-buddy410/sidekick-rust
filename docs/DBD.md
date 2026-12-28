# DBD — Sidekick

- Pemilik: pemilik proyek · Penyusun awal: maintainer · **Arah visual: desainer** · Versi 1.3 · 2026-12-01 · Status: draft 1.3; ikon v5B dan glyph v4 FINAL dan terpasang; arah tampilan clean (§10), tampilan v1.2 (§12) menunggu desainer; tampilan v1.3 (§14) dijawab desainer 02-12, sisanya dijawab lewat tambahan brief pada hari yang sama (§14); review desainer atas build 03-12: sepuluh temuan (B-1 sampai B-10), semuanya diperbaiki dan lulus cek ulang, build digabung ke `main` 03-12; TERBUKA: D-36 (sesudah PRD K25; bawaan setelannya mati di 1.3.0, menyala sejak 1.3.1) dan bagian build yang belum dinilai desainer (§14); D-37 (pembaruan app, PRD K28, dan panel About 1.3.1; §15–§16; terbuka, dan menurut PRD K29 kode boleh jalan lebih dulu lalu desainer meninjau build); D-38 (warna kuota menurut sisa, PRD K30; §17–§18; terbuka, build boleh jalan dengan token usulan maintainer). Sesudah review desainer atas build 1.3.3 (04-12, §19): D-38 dijawab; D-37 dijawab sebagian; enam temuan ditunda ke v1.3.5 (B-5 sampai B-10 milik review itu); D-39 (kata baru PRD K31) terbuka; PRD K32 (05-12) menambah dua butir kata ke D-39 (g dan i), D-39 tetap terbuka; PRD K33 dan K34 (05-12, v1.3.6) tidak menambah kata atau rupa; v1.4 (PRD K35, 07-12): lingkup disetujui pemilik, batas teknis di §20, D-40 sampai D-43 terbuka dan belum ditanyakan ke desainer (§21); PRD K36 (07-12 ±18:3x WITA) menjawab Q68–Q73 dan membatasi isi papan worker, tanpa menambah kata atau rupa final; rincian teknis tetap usul penyusun sampai ringkasan disetujui
- Disusun bersama agen LLM (Claude Fable 5.2).
- 2026-11-27: arah v1 "panel instrumen yang diam" (monokrom sistem, ikon grafit + kotak hijau) DITOLAK pemilik ("masih AI-SLOP",
  "icon aku kurang suka", "color palete terlalu basic"). §3–6 di bawah = v2 dan sesudahnya. Arsip v1 dan bahan desain
  (referensi, PNG, sumber mockup) disimpan desainer di luar repo.
- 2026-11-27 v3: pemilik "aku suka logo A", "warna aku suka tapi kurang dikit aja, coba biar bisa keliatan macbook dan macmini nya
  tersambung"; multi-worker MASUK v1 (1 host + 1–N worker, dirancang sampai 3, saklar per worker). Bahan mockup di luar repo.

## 1. Batas yang sudah pasti (teknis, bukan selera)
- Platform: macOS 14+, SwiftUI; menu bar (`MenuBarExtra`, gaya `.window`) + satu jendela (sidebar 4 bagian: Ringkasan,
  Riwayat, Alat, Pengaturan).
- Ikon menu bar: template image monokrom (mengikuti terang/gelap menu bar), lebar ≤ 22 pt; status warna hanya untuk
  merah (gagal). Angka job sebagai teks di samping ikon.
- Ikon status di dalam app: SF Symbols (sudah dipakai prototipe: `laptopcomputer`, `cable.connector`, `wifi`,
  `externaldrive.fill`, `bolt.horizontal.fill`, `gauge`, `gearshape.2`).
- Terang & gelap wajib; mengikuti sistem.
- Dua bahasa: Inggris (dasar) + Indonesia (pemilik 27-11). Tata letak harus muat teks Indonesia yang ±30% lebih panjang.
- Aksesibilitas: kontras teks ≥ 4.5:1 (cek `antislop-human` contrast-check.py); status tidak hanya dengan warna
  (selalu ada teks/ikon); semua tombol bisa dicapai keyboard dan berlabel VoiceOver.
- Rasa native: ikuti `apple-hig-rasa`; jangan meniru gaya web (kartu bayangan tebal, gradien).

## 2. Referensi fungsi (prototipe yang sudah jalan)
- Prototipe menu bar SwiftBar di host (plugin `*.30s.sh`, satu ssh per siklus) dan di worker (status lokal).
Isi dan urutan baris di prototipe = isi minimum S2 (AFD.md).

## 3. [DESAINER] Arah visual v3 (Tinta & Petrol + tautan terlihat)
- Palet, tipografi, dan aturan v2 tetap. Tambahan v3: **tautan host ↔ worker digambar sebagai kabel sungguhan** di S1, S2, S3,
  dengan gambar perangkat yang sama dengan ikon A (Mac mini slab, MacBook layar + alas, Mac Studio kubus).
- **Bahasa garis** (satu sistem di semua layar):
  - Gaya garis = jalur: Thunderbolt utuh · LAN putus panjang · Wi-Fi titik · VPN putus-titik.
  - Warna = keadaan: petrol hidup · abu dimatikan (saklar off) · vermilion tak terjangkau (saklar on, putus).
  - Tidak tersambung = celah di tengah garis + perangkat redup + teks keadaan + jam. Tidak pernah hanya warna.
  - Garis dari Mac mini disebar per worker (asal tidak bertumpuk), berakhir di colokan sisi kiri perangkat.
- **Multi-worker:** satu host kiri, 1–3 worker kanan, satu baris per worker berisi nama, jalur · latensi, beban, dan
  **saklar sendiri** (`Toggle(.switch)` tint petrol; off = worker dilepas). 1 worker = keadaan utama dan tetap rapi.
- **Gerak:** garis berganti gaya/warna dengan crossfade 200 ms saat keadaan berubah; tanpa denyut dekoratif. Reduce Motion = statis.
- Dibuang dari v2 (review maintainer): sparkline 10 menit, titik petrol di tiap job, latar failBg di baris tabel.

## 4. [DESAINER] Token
Tetap v2 (token v2 di `app/Sources/Theme.swift`, tabel kontras di v0.2, semua pasangan ≥ 4,5:1). Perubahan v3:
- Header kolom tabel & "Semua normal." pakai `text` (bukan `text2`) supaya kontras tinggi di semua latar.
- Saklar off: track `text2` 75% (terang, #848891 = 3,38:1 ke surface) / 70% (gelap, #757A84 = 3,79:1) supaya lolos 3:1
  (WCAG 1.4.11; 55% lama = 2,32:1, gagal); on = `accent`. Toggle native tidak mewarnai track off, jadi pakai ToggleStyle sendiri
  (tetap `Toggle`, peran AX checkbox). Review build 27-11.
  On di gelap: track = AccentColor gelap #2F7772, bukan token `accent` #79B7B2 (knob putih di #79B7B2 = 2,28:1, gagal;
  di #2F7772 = 5,25:1, track 3,11:1 ke surface). Terang tetap #2B6B66 (knob 6,18:1). Review v3b 27-11.
- Release (konfirmasi Lepas) = `.borderedProminent` native, terisi AccentColor selama app aktif: gelap #307772 teks putih
  5,24:1, terang #2C6B66 6,17:1. Abu #303136 di bukti v3b berasal dari alat uji: `cua-driver press_key` mode foreground
  mengembalikan app depan sebelumnya setelah tiap tombol (AXFrontmost true→false; panel tetap keyWindow), dan AppKit menggambar prominent di app tidak aktif
  dengan abu. Dibuka dengan klik (jalur pengguna) tetap terisi. Tidak diubah. Bukti: build-review/2026-11-27-v3d/r2/. Review v3b R-2.
- Garis tautan: S2 2,5 pt, S3 3,5 pt; colokan 2,2× lebar garis.
- Lama job ditulis kata (EN "3 min 12 s", ID "3 mnt 12 dtk") agar tidak tertukar dengan jam mulai (hh:mm).
- Data mockup konsisten: SSD putus 14:30 di semua layar; mulai + lama = jam cek 14:32.

## 5. [DESAINER] Komponen & layar
PNG di `desain/png/v3/` (`terang|gelap` × `en|id`). Ringkas: `00-ringkas-v3.png`. Sumber: `src/v3.swift` (`swift v3.swift`).
**S1 menu bar, v4 FINAL (29-11, menggantikan v3 di bawah):** satu glyph 22×16 pt untuk 1–3 worker: Mac mini kiri-bawah +
MacBook kanan-atas + satu tautan. Keadaan tautan: TB = kabel utuh; LAN/Wi-Fi/VPN = 4 titik bulat 2×2 px; off = tanpa kabel +
laptop 40%; terputus = dua ujung berhenti + garis miring 2 pt. 2–3 worker = tautan utama + angka jumlah worker kanan-bawah
(prioritas: ada terputus → terputus; ada TB → utuh; sisanya titik; semua off → off). Detail per worker di S2/S3.
Masalah = `!` vermilion; job = angka (tidak berubah). Template + sumber: berkas desain di luar repo; geometri di `app/Sources/MenuBarGlyph.swift`.
~~v3: glyph hanya KEADAAN; 2–3 worker = glyph kipas; tak terjangkau = celah 2 px.~~
**S2 menu** (`S2-menu-<keadaan>-*`, keadaan: 1w-normal, 1w-wifi, 1w-vpn, 1w-off, 1w-ssd, 3w-normal, 3w-masalah, 3w-ssd):
kepala → blok masalah (bila ada) → **pita tautan** (host kiri, baris worker kanan + saklar) → SSD bersama, Proxy model
(`20128 → <worker>`) → job (baris 1 perintah mono + lama; baris 2 `worker · folder` bila >1 worker atau jalan di host)
→ Buka/Segarkan/Keluar. Semua worker off = "n berjalan di host" amber.
**S3 Ringkasan** (`S3-ringkasan-<keadaan>-*`): panel topologi = host (nama + CPU/RAM/disk) dengan garis ke tiap worker; baris
worker: nama, jalur · latensi, jumlah job, CPU/RAM/disk (off = "–"), saklar. Panel layanan; tabel job (Perintah, Folder,
Worker [hanya >1 worker], Mulai, Lama). Tinggi jendela mengikuti isi (sepertiga bawah kosong v2 dibuang).
**S4 Riwayat:** tetap v2; perbaikan: header kolom `text`, baris `exit 1` di log pakai `fail` gelap `#FF7A6B` di atas `raised`.
**S5–S7, mode worker:** tetap seperti v0.2; S6 Pengaturan menambah daftar worker (tambah/hapus, alias kabel/LAN/VPN, Uji).
Build T6 (28-11, review desainer 28-11: belum lulus A-1..5; perbaikan T6b `434d5ca` lulus; berkas review di luar repo). Diterima desainer: ↑/↓ bukan
seret; daftar kecuali alat = satu field S6 (bukan toggle per baris S5); "Pasang n di <Mac>" menggantikan "Samakan"; notifikasi R9
tanpa toggle per jenis (R9 wajib); S7 tetap 560×620. Saklar di Form (buka saat login) juga `Switch` §4, bukan Toggle native.
S5 = segmented per worker + panel per kategori + tombol "Pasang n di <worker>" + log berjalan;
S6 = `Form(.grouped)`, simpan lewat `sidekick config set` (.bak + atomik), urutkan dengan tombol ↑/↓ (bukan seret, WCAG 2.5.7);
S7 = jendela 560 pt, 5 langkah (worker: 3), Lanjut aktif setelah Uji LAN lulus / doctor folder lulus. Teks sekunder Form diberi token
`text2` (sistem secondary di kanvas krem terukur 3,87:1).
Peran di S7 (T7a, 28-11): `Picker(.segmented)` Host/Worker + satu baris penjelas `text2` di bawahnya, menggantikan
`.radioGroup`. Alasan: lingkar radio yang belum dipilih terukur 1,24:1 (terang) / 1,34:1 (gelap) ke kartu dan tidak bisa
diwarnai tanpa meniru kontrol sistem. Segmen terpilih = isian aksen 5,31:1 (terang) / 3,36:1 (gelap) ke kartu, label
segmen 11–13:1; segmen yang belum dipilih dikenali dari teksnya (WCAG 1.4.11 tidak menuntut batas untuk itu).
**Mockup ≠ kode:** komponen native wajib (`Table`, `Toggle`, `Picker`); garis tautan = `Canvas`/`Shape` kecil.

## 6. [DESAINER] Logo & ikon app: A Tautan (DIPILIH pemilik 27-11)
- Master 1024 `ikon-A-1024.png`: badan tinta, MacBook + Mac mini grafit (lebih terang dari v2 agar siluet terbaca), kabel
  petrol melengkung dengan dua colokan, isi diperkecil 90% ke zona aman.
- 16/32 px digambar ulang (`ikon-A-16.png`, `ikon-A-32.png`): tanpa colokan/kilap, bentuk lebih besar, kabel tebal.
  `ikon-A.iconset/` + `ikon-A.icns` siap dipakai. Papan: `ikon-A-papan.png`.
- **Catatan QA (belum lulus penuh):** 32 px terbaca (dua perangkat + kabel); **16 px masih lemah** (Mac mini menyatu
  dengan kabel). Sudah 2 putaran; putaran berikut sebaiknya di Icon Composer dengan pixel-snap manual, dan uji di Finder/Dock asli.
- Wordmark "Sidekick" SF Pro Semibold, tracking −2%. Susun ulang di Icon Composer (latar · perangkat · kabel) untuk Liquid Glass/tinted.
- **28-11 kata pemilik** (setelah melihat papan v3): "kita revisi lagi yuk"; atas kritik desainer (Mac mini tampak depan mirip SSD,
  kabel paling menonjol, datar untuk Tahoe, 16 px lemah) + usul v4 (sudut 3/4, satu alas + bayangan, kabel tipis, palet
  tetap, 16/32 px + glyph digambar ulang, 3 opsi): "coba rombak sesuai usul mu dulu". Putaran v4 (berkas desain di luar repo).
- **28-11 kata pemilik** (draf v4 opsi 2 Dekat & 3 Kabel S): "aku suka asset opsi 2, tapi kabelnya aku suka opsi 3" +
  "coba buat color palete yang lain". → gabungan (perangkat opsi 2 + kabel fisik S opsi 3) × 4 palet (berkas desain di luar repo).
- **28-11 kata pemilik** (papan 4 palet): "aku suka yang no 4" (P4 Kertas Terang), "warna laptop tetap seperti itu" (space black),
  "warna mac mini ganti ke silver", "peletakannya sesuaikan seperti yang tadi, bentuk S, mac mini di kiri, laptop di kanan".
  → putaran P4-S (berkas desain di luar repo).
- **28-11 kata pemilik** (papan P4-S): "nice ini" → versi terang disetujui. "tinggal buat versi dock gelap, pakai kabel warna
  hijau dan layar jadi hijau? dan macbook dirubah jadi silver". Lalu: "atau buat jadi mac mini di hubungkan 2 macbook?
  dengan mac mini ditengah" (cocok dengan multi-worker §3). → dua tata letak (1 MacBook / 2 MacBook, Mac mini tengah) ×
  terang + gelap-hijau, untuk dipilih. Varian gelap = ikon Dark appearance macOS.
- **28-11 kata pemilik** (banding terang vs gelap-hijau): "bagus ini" → varian gelap (kabel + layar hijau, MacBook silver)
  DISETUJUI. "aku menunggu yang versi 2 macbook 1 macmini" → varian DUO sedang dibuat.
- **28-11 kata pemilik** (banding 1 vs 2 MacBook): setuju 1 MacBook untuk ikon app. "aku sudah suka, cuman kurang elegan
  saja untuk icon apps, kurang dimana ya? ada saran? atau pakai agent reach buat cari referensi".
- **28-11 kata pemilik** (atas diagnosis + usul A Rapikan / B Tampak depan [rekomendasi desainer] / C Simbol): "aku ikut
  saran mu" → putaran v5 = A + B, palet terang/gelap tetap (berkas desain di luar repo).
- **28-11 kata pemilik** (banding v4 / v5 A / v5 B; desainer menilai B paling lemah dan mengusulkan A): "5B gas finalkan"
  → **v5 B Tampak depan DIPILIH**, terang + gelap. Finalisasi: kabel masuk sisi alas (bukan muka depan), layar terang
  diredam, Mac mini terpisah jelas dari alas, margin tepi, 16/32 px digambar ulang.
- **FINAL 28-11 23:30:** ikon v5 B (terang default + gelap), diserahkan ke maintainer untuk dipasang.
  Berkas desain di luar repo.
- **29-11 pemilik "gas B":** ikon app = `AppIcon.icon` lewat actool, ikut Dark mode sistem; 16/32 px dirender sistem (sedikit lebih kabur, diterima). Cadangan macOS 14–15: actool hanya membuat .icns sampai 256 px, jadi `CFBundleIconFile` memakai .icns buatan tangan.

## 7. Batas teknis layar v1.0 (bukan selera, jangan diubah)
Permukaan baru yang perlu arah desainer: tab Papan (S8), halaman web untuk HP (S9), baris log langsung di Ringkasan
(R22), menu mode worker (S10), dan teks pesan Telegram. Yang sudah pasti secara teknis:
- Papan: empat kolom, urut tetap Perlu keputusanmu · Sedang kerja · Selesai hari ini · Macet atau terlewat. Kartu
  berisi agen, harness, mesin, sedang apa, sejak kapan. Kartu tanpa aksi buka tidak bisa diklik. Lebar jendela
  mengikuti S3; di layar sempit kolom menumpuk.
- Halaman web: lebar 360–430 px harus enak dibaca (dipakai dari HP), terang dan gelap mengikuti sistem, dua bahasa
  (Inggris dan Indonesia). Data dibaca dari `board.json`; tidak ada tombol yang menjalankan aksi.
- Keterbacaan tetap: kontras ≥4,5:1 (cek `antislop-human` contrast-check.py); status tidak hanya dibedakan warna;
  semua kartu dan tombol bisa dicapai keyboard dan berlabel VoiceOver; Reduce Motion dihormati.
- Log langsung: lima baris terakhir, font monospace yang sudah dipakai S5, baris yang terpotong diberi elipsis.
- Pesan Telegram: teks biasa, tanpa markdown; memuat label, mesin, lama, dan kode keluar.
- Nama worker, jalur (kabel/LAN/VPN), dan angka mengikuti data sungguhan; tidak ada angka contoh di UI.

## 8. [DESAINER] Keputusan v1.0 (final 29-11, web opsi B dipilih pemilik)
Spesifikasi lengkap (angka, jarak, string EN/ID) dan tabel kontras ada di paket desain v1.0 yang dikirim terpisah, tidak
disalin ke repo. Yang mengikat build:
- **Tab Papan (S8):** di sidebar sesudah Ringkasan (Ringkasan · Papan · Riwayat · Alat · Pengaturan), tanpa ikon, dengan
  angka jumlah kartu decide (text2) seperti hitungan gagal di Riwayat. Ringkasan tetap halaman buka.
- **Kartu:** ringkas 3 baris (agen + harness · sedang apa, maks 2 baris · mesin + waktu/alasan). Empat keadaan dibedakan
  oleh kolom, judul kolom, simbol, dan teks waktu/alasan; warna hanya pada simbol dan baris alasan/umur. Kartu tanpa aksi
  buka tidak bisa diklik.
- **Halaman web (S9): tab per kolom.** Kontrol segmen empat tab (Keputusan · Kerja · Selesai · Macet) dengan jumlah,
  menempel di atas; satu kolom tampil. Mesin, Pemakaian 9router, dan baris Sumber di luar tab.
  - Saat halaman dibuka atau dimuat ulang, tab yang terbuka selalu Keputusan. Penyegaran data mempertahankan tab pilihan.
  - Angka di tab Macet memakai warna `fail` kalau isinya > 0 (terpilih atau tidak). Angka tab lain dan Macet = 0 tetap
    `text`. Kontras terendah 4,70:1 (terang, tab tak terpilih).
  - Lebar ≥ 960 px: tetap tab, kartu di panel jadi 2 kolom.
  - Keyboard: roving tabindex, ←/→ berputar, Home/End, Tab berikutnya ke panel; `tablist/tab/tabpanel` berlabel
    "<nama kolom>, <jumlah>".
- **Pemakaian 9router:** di bawah papan (app dan web), tanpa kolom biaya; tanpa 9router panel hilang.
- **Sumber:** N = entri `sources[]` dengan `ok: true`; Hermes Kanban dan chat Hermes dihitung 2; 9router bukan sumber.
- **Telegram:** teks biasa tanpa markdown dan tanpa emoji. Baris 1 = keadaan · subjek. Kejadian ≤ 4 baris, ringkasan
  harian ≤ 8 baris, baris keputusan di urutan 2.
- **Log di Ringkasan:** hanya tampil saat ada job berjalan yang punya log; tinggi tetap 5 baris, baris terbaru `text`,
  empat lainnya text2.

## 9. Batas teknis tampilan clean v1.1 (bukan selera, jangan diubah)
Permukaan baru: tampilan clean per mesin (S11, AFD §9). Acuan yang sudah ada dan tetap berlaku: bahasa garis dan
gambar perangkat §3, token §4, aturan komponen native §5, batas keterbacaan §7, keputusan §8 dan paket desain v1.0
(di luar repo). Yang sudah pasti secara teknis:
- Satu kartu per mesin, host lebih dulu, lalu worker menurut urutan config (sama dengan S3).
- Isi kartu: nama mesin, versi Mole, sisa disk dan ambang, ukuran yang bisa dibersihkan otomatis, ukuran yang hanya
  dilapor (per golongan), pembersihan terakhir (jam, ukuran yang dibebaskan, pemicu, hasil). Sumber: BSD §7.2.
- Angka mengikuti data sungguhan, satuan lewat `fmtBytes` (`app/Sources/Theme.swift:159`); tidak ada angka contoh.
- Semua kondisi AFD §11 punya tampilan. Keadaan tidak hanya dibedakan warna: di bawah ambang, sibuk, gagal, dan Mole
  belum terpasang masing-masing punya teks.
- Aksi: Periksa (tidak menghapus), Bersihkan (menghapus permanen: wajib konfirmasi yang menyebut mesin dan ukuran,
  dan bukan tombol bawaan Return), pasang Mole (worker). Golongan lapor tidak punya tombol hapus (AFD A14 hanya CLI).
- Tombol yang mati menyertakan alasan sebagai teks, bukan hanya diredupkan.
- Komponen yang sudah ada dipakai ulang: `Panel` (`app/Sources/Window.swift:57`) atau `CardBox`
  (`app/Sources/Board.swift:285`), baris perbaikan `FixLine` (`app/Sources/Screens.swift:56`), log berjalan `LiveRun`
  (`app/Sources/Model.swift:242`). Token tidak bertambah; `warn` dan `fail` dari `app/Sources/Theme.swift:17`–`18`.
- Aksesibilitas: kontras teks ≥ 4,5:1 dan komponen ≥ 3:1 (`antislop-human` contrast-check.py); semua tombol dicapai
  dengan Tab; tiap kartu satu elemen VoiceOver berisi mesin, sisa disk, yang bisa dibersihkan, dan pembersihan
  terakhir; selesai atau gagal diumumkan (pola `app/Sources/Screens.swift:777`); indikator kerja punya teks; Reduce
  Motion dihormati.
- Dua bahasa; tata letak muat teks Indonesia yang ±30% lebih panjang (§1).
- Pesan Telegram mengikuti aturan §8: teks biasa, kejadian ≤ 4 baris, baris 1 = keadaan · subjek.
- Halaman web (S9) dan ikon menu bar tidak berubah di v1.1, kecuali desainer memutuskan lain di §10.

## 10. [DESAINER] Tampilan clean v1.1: TERBUKA
Belum ada arah desainer untuk permukaan ini. Penyusun tidak mengisi butir di bawah; app (T28) menunggu jawabannya.
| ID | Butir | Catatan fakta (bukan usulan) |
|---|---|---|
| D-1 | Letak: tab sendiri di sidebar atau bagian di tab Alat; nama EN dan ID | K14 menyebut dua tempat: daftar alat dan tampilan clean per mesin. Sidebar sekarang lima butir (`app/Sources/Window.swift:5`) |
| D-2 | Bentuk kartu dan hierarki angka: mana yang paling menonjol, sisa disk atau yang bisa dibersihkan | satu kartu memuat empat kelompok angka |
| D-3 | Cara menggambarkan sisa disk terhadap ambang (angka saja atau ukuran visual) | |
| D-4 | Simbol dan warna untuk di bawah ambang, sibuk, gagal, Mole belum terpasang | token yang ada: `warn`, `fail`, `text2` |
| D-5 | Sisa disk di bawah ambang ikut menandai ikon menu bar atau S2? | R16 sekarang hanya SSD dan tunnel |
| D-6 | Kata final tombol, konfirmasi, dan tiap kondisi AFD §11, EN dan ID | teks di AFD §11 adalah isi, bukan kata final |
| D-7 | Teks pesan Telegram untuk AFD A11 dan A12 | aturan §8 berlaku |
| D-8 | Mockup dan keadaan yang perlu digambar | 12 kondisi di AFD §11 |

## 11. Batas teknis tampilan v1.2 (bukan selera, jangan diubah)
Permukaan baru: tombol di kartu (S8, S9), form Jawab (S12), daftar kartu basi (S13), halaman login (S14), Keluar dan
nama akun di S9 (AFD §12). Acuan yang tetap berlaku: §3–§5, batas keterbacaan §7, keputusan §8, paket desain v1.0
(di luar repo). Perubahan atas keputusan K16 dan K17: kalimat §7 bahwa halaman web tidak punya tombol yang menjalankan
aksi tidak berlaku lagi untuk kartu yang punya `actions`; untuk kartu lain §7 dan §8 tetap. Yang sudah pasti secara
teknis:
- Tombol hanya tampil untuk aksi yang ada di `actions` kartu itu, dan Buka di Telegram hanya kalau `chat` terisi
  (BSD §8.2). Kartu sumber lain, empat kolom, dan urutannya tidak berubah.
- Pertanyaan bot (`ask`) sampai 1000 karakter, teks biasa: tidak dirender sebagai markdown atau HTML. Di kartu boleh
  dipotong dengan elipsis; di S12 tampil utuh dan bisa digulir.
- Kolom jawaban: banyak baris, label yang terlihat (bukan hanya teks contoh), batas 2000 karakter dengan penghitung.
  Di web ukuran huruf kolom isian paling kecil 16 px; di bawah itu Safari iOS memperbesar halaman saat kolom dipilih
  (perilaku yang dikenal, tidak diuji di sesi ini).
- Draf jawaban tidak boleh hilang saat papan menyegarkan diri tiap 30 dtk (TRD §14.2 butir 14): selama form terbuka,
  bagian itu tidak digambar ulang.
- Web di HP: lebar 360–430 px (§7); sasaran sentuh tombol paling kecil 44 × 44 px (pedoman Apple untuk layar
  sentuh); form tetap terlihat saat papan ketik HP terbuka.
- S14 memakai `<form method="post">` asli dengan `autocomplete="username"` dan `autocomplete="current-password"`,
  supaya pengelola sandi di HP bisa mengisi. `method="post"` wajib: tanpa itu sandi masuk ke alamat halaman kalau
  skripnya gagal. Halaman login tidak memuat isi papan. Pesan salah tidak membedakan akun dari sandi.
- Tutup tidak bisa dibatalkan dari Sidekick: wajib konfirmasi yang menyebut agen, judul, dan umur kartu, dan bukan
  tombol bawaan Return (pola §9).
- Semua kondisi AFD §14 punya tampilan. Keadaan tidak hanya dibedakan warna. Tombol yang mati menyertakan alasan
  sebagai teks (§9). Indikator kerja punya teks.
- Fokus: membuka form memindah fokus ke kolom jawaban; menutupnya mengembalikan fokus ke tombol asal; Esc = Batal.
  Sesudah kartu hilang karena aksinya berhasil, fokus pindah ke kartu berikutnya, bukan ke awal halaman.
- Hasil aksi diumumkan ke pembaca layar: di web lewat elemen `aria-live` yang sudah ada (`cli/web/index.html:170`), di
  app lewat pengumuman aksesibilitas (pola `app/Sources/Screens.swift:777`).
- App: kartu sekarang satu elemen VoiceOver yang menyembunyikan anaknya (`app/Sources/Board.swift:275`). Tiap aksi
  harus tetap terjangkau VoiceOver dan keyboard: Tab menjangkau tombol, Return pada kartu tetap membuka harness
  (`app/Sources/Board.swift:154`).
- Mode demo menampilkan tombol tetapi tidak menjalankan apa pun (pola `app/Sources/Board.swift:274`).
- Kontras teks ≥ 4,5:1 dan komponen ≥ 3:1 (`antislop-human` contrast-check.py). Token tidak bertambah; `warn` dan
  `fail` dari `app/Sources/Theme.swift:17`–`18`. Reduce Motion dihormati.
- Dua bahasa; tata letak muat teks Indonesia yang ±30% lebih panjang (§1).
- Teks kaki halaman web sekarang menyebut halaman hanya membaca (`cli/web/index.html:190`, `212`). Itu tidak benar
  lagi saat `web.login` menyala; kata penggantinya D-15.
- Pesan Telegram saat login terkunci mengikuti aturan §8: teks biasa, ≤ 4 baris, baris 1 = keadaan · subjek.

## 12. [DESAINER] Tampilan v1.2: TERBUKA
Belum ada arah desainer untuk permukaan ini. Penyusun tidak mengisi butir di bawah; halaman web (T37) dan app (T38)
menunggu jawabannya. Nama tombol di AFD §12–§14 (Jawab, Lanjut, Tutup, Buka di Telegram, Masuk, Keluar) adalah isi,
bukan kata final.
| ID | Butir | Catatan fakta (bukan usulan) |
|---|---|---|
| D-9 | Letak tombol di kartu: di dalam kartu ringkas, atau baru muncul saat kartu dipilih atau dibuka | kartu sekarang 3 baris dan klik = buka harness (§8) |
| D-10 | Bentuk S12 di app dan di web: lembar, panel, halaman sendiri, atau melebar di tempat | di HP form dipakai sambil papan ketik terbuka |
| D-11 | Letak dan nama S13, EN dan ID: bagian sendiri, saringan di kolom Keputusan dan Macet, atau tab baru | web 4 tab (§8); sidebar app 5 butir (`app/Sources/Window.swift:5`) |
| D-12 | Tanda kartu basi di kolom biasa | kartu sudah menampilkan lama menunggu; token yang ada: `warn`, `fail`, `text2` |
| D-13 | Hierarki tombol dalam satu kartu, dan rupa Tutup sebagai aksi yang tidak bisa dibatalkan | satu kartu bisa punya sampai empat aksi |
| D-14 | Halaman login: tata letak, logo, teks bantuan | isinya dua kolom isian dan satu tombol |
| D-15 | Kata final tombol, konfirmasi, tiap kondisi AFD §14, dan teks kaki halaman, EN dan ID | teks di AFD adalah isi, bukan kata final |
| D-16 | Simbol dan teks untuk alasan baru `triage` dan `waiting-bot` di kolom Macet | R63; alasan yang ada: gagal, diblokir, tanpa kabar |
| D-17 | Kartu basi dihitung terpisah di tab atau sidebar? | sidebar menampilkan jumlah `decide` (§8) |
| D-18 | Teks pesan Telegram saat login terkunci | aturan §8 berlaku |
| D-19 | Mockup dan keadaan yang perlu digambar | 19 kondisi di AFD §14 |

## 13. Batas teknis tampilan v1.3 (bukan selera, jangan diubah)
Permukaan baru: kuota model (S15) di app host, app worker, dan web; kartu kesehatan worker (S16) dan statistik worker
(S17) di app host; antrean job (S18) di app host dan web; isian baru di Pengaturan (AFD §15). Acuan yang tetap
berlaku: §3–§5, batas keterbacaan §7, keputusan
§8, batas §9 dan §11, paket desain v1.0 (di luar repo). Yang sudah pasti secara teknis:
- Kuota dikelompokkan per mesin, host lebih dulu, lalu worker menurut urutan config (sama dengan S3 dan §9). Di dalam
  mesin, per sumber. Sumber: BSD §9.2.
- Isi satu sumber: nama sumber, paket (kalau ada), tiap jendela dengan nama (`5h`, `7d`, `7d <model>`), persen
  terpakai, dan waktu reset; saldo kredit (kalau ada); keadaan; jam data. Jumlah jendela per sumber tidak tetap:
  2 pada Codex (HASIL-SPIKE); pada Claude terlihat 02-12 (TRD T-24): pada akun uji hanya jendela 7 hari yang
  terisi, jendela 5 jam dan jendela per model kosong, jadi satu sumber bisa tampil dengan satu jendela saja.
- Provider memberi persen TERPAKAI, bukan sisa. Kalau tampilan memakai sisa, angkanya 100 dikurangi terpakai dan
  labelnya harus menyebut yang mana.
- Ambang hampir habis dari pemilik dinyatakan dalam SISA: di bawah 10% (PRD K20, `quota.lowPct`). Tanda di tampilan
  dan pesan Telegram memakai ambang yang sama, jadi angka di pesan dan angka di layar harus bisa dicocokkan tanpa
  berhitung.
- Waktu reset diberikan sebagai jam mutlak dengan zona. Jendela 5 jam dan 7 hari berbeda jauh, jadi tampilan harus
  tetap terbaca untuk reset 40 menit lagi dan untuk reset 3 hari lagi.
- Enam keadaan sumber (AFD A27) dan semua kondisi AFD §17 punya tampilan. Keadaan tidak hanya dibedakan warna:
  hampir habis, habis, perlu login, perlu izin, dan gagal masing-masing punya teks.
- Angka terakhir yang sukses tetap tampil saat sumber gagal, bersama jamnya, dan harus terbedakan dari angka segar.
- Tidak ada email, nama akun, atau id akun di tampilan mana pun: datanya memang tidak dibawa (TRD §15.4 butir 5).
- Kuota hanya-baca. Satu-satunya tombol di S15 adalah izin Keychain, dan hanya di mesin tempat butir itu berada.
- App worker tidak punya tab Papan dan Alat (`app/Sources/Window.swift:18`), sedangkan panel pemakaian di host ada
  di bawah papan (`app/Sources/Board.swift:128`): di worker kuota butuh tempat lain. Menu mode worker sekarang
  berisi job dan layanan (`app/Sources/App.swift:130`). PRD K35 (v1.4): app worker mendapat Papan hanya-baca
  (§20).
- Web: lebar 360–430 px (§7), sasaran sentuh 44 × 44 px (§11). Bagian yang ada sekarang, urut dari atas: Mesin, tab
  kolom, Pemakaian 9router, Sumber (`cli/web/index.html:492`, `535`). Kuota hanya tampil untuk sesi yang masuk
  (PRD K23).
- Panel Pemakaian 9router (R36) tetap ada dan berbeda artinya: hitungan request dan token hari ini, bukan kuota.
- Kartu kesehatan: satu per worker, tidak untuk host. Isi: BSD §9.4. Tiap butir yang lewat ambang punya teks.
  Sumber suhu disebut (pembaca terpasang atau tanda perlambatan macOS), karena keduanya tidak setara.
- Aksi: Periksa update (tidak mengubah apa pun), Perbarui app (menimpa app di worker: wajib konfirmasi, bukan tombol
  bawaan Return, pola §9), Aktifkan pembacaan suhu (memunculkan jendela sandi admin macOS; hanya di app worker).
  Tombol yang mati menyertakan alasan sebagai teks (§9).
- Statistik: angka per hari mengikuti data; rentangnya terbatas isi riwayat (TRD §15.2 butir 9), jadi rentang yang
  tampil harus disebut. Lama job memakai format kata §4.
- Angka mengikuti data sungguhan; satuan disk lewat `fmtBytes` (`app/Sources/Theme.swift:159`); tidak ada angka contoh.
- Komponen yang sudah ada dipakai ulang: `Panel` (`app/Sources/Window.swift:57`), `CardBox`
  (`app/Sources/Board.swift:495`), `FixLine` (`app/Sources/Screens.swift:65`). Token tidak bertambah; `warn` dan
  `fail` dari `app/Sources/Theme.swift:17`–`18`.
- Aksesibilitas: kontras teks ≥ 4,5:1 dan komponen ≥ 3:1 (`antislop-human` contrast-check.py); ukuran visual (kalau
  ada) punya nilai teks yang dibaca VoiceOver; tiap sumber satu elemen VoiceOver berisi mesin, sumber, jendela,
  persen, dan reset; perubahan ke habis atau perlu login diumumkan (pola `app/Sources/Board.swift:83`, di web lewat
  `cli/web/index.html:223`); Reduce Motion dihormati.
- Dua bahasa; tata letak muat teks Indonesia yang ±30% lebih panjang (§1).
- Pesan Telegram kesehatan, kuota hampir habis, dan batas tunggu lewat mengikuti aturan §8: teks biasa, kejadian
  ≤ 4 baris, baris 1 = keadaan · subjek. Isi tiap pesan: BSD §9.7.
- Antrean (S18): satu baris per job antre, urut dari yang paling lama menunggu; isinya urutan, label atau perintah,
  worker yang ditunggu, dan sejak kapan (BSD §9.3). Hanya-baca: tidak ada tombol batal atau ubah urutan. Jumlahnya
  tidak dibatasi, jadi daftar harus tetap terbaca saat panjang. Job antre bukan kartu papan: empat kolom (§7) tidak
  bertambah. Yang antre adalah job `run`; job CI tidak antre (PRD K21), jadi ia hanya muncul sebagai job berjalan.
- Tiap worker sekarang bisa memuat lebih dari satu job (bawaan 2) dan punya hitungan yang menunggu. Teks yang ada
  hanya menyebut jumlah job (`app/Sources/App.swift:359`, `cli/web/index.html:503`); penuh atau belum penuh tidak
  boleh hanya dibedakan warna.
- Riwayat (S4) mendapat satu hasil baru: kedaluwarsa (batas tunggu lewat, perintah tidak pernah jalan). Ia harus
  terbedakan dari gagal dengan teks; app v1.2 menampilkannya sebagai gagal (`app/Sources/Model.swift:135`).
- Kuota tidak tampil di ikon menu bar dan R16 tidak berubah (PRD K23). Angka ikon saat ada job antre: D-34.

## 14. [DESAINER] Tampilan v1.3 (arah desainer 02-12, review build 03-12 lulus; TERBUKA: D-36 dan yang belum dinilai)
Desainer menjawab D-20 sampai D-35 pada 02-12 lewat brief dan mockup v1.3 di luar repo. Dua pilihan selera di dalamnya
disetujui pemilik (PRD K24): Kuota dan Worker menjadi butir sidebar sendiri, dan kedaluwarsa berwarna `warn`. Tabel
pertama = pertanyaan dan fakta dari penyusun, tidak diubah. Tabel kedua = jawaban desainer, diringkas penyusun;
angka, jarak, dan seluruh string EN dan ID ada di brief itu dan tidak disalin ke repo (pola §8). Token tidak
bertambah; kontras teks terendah menurut brief 4,82:1 (belum dicek ulang penyusun). Yang tidak dijawab brief pertama didaftar di bawah
tabel kedua; semuanya dijawab desainer lewat tambahan brief pada hari yang sama, sesudah K24 (jawabannya ditulis di
tiap butir). Nama di AFD §15–§17 adalah isi, bukan kata final. Jawaban pemilik
01-12 (PRD K20) menambah antrean dan pesan kuota: D-33 sampai D-35, dan mengubah D-31 serta D-32. PRD K23 menjawab
separuh D-26 (ikon menu bar) dan mengikat kata di D-29. PRD K25 (02-12, sesudah brief) menambah D-36, yang belum
ditanyakan ke desainer.
| ID | Butir | Catatan fakta (bukan usulan) |
|---|---|---|
| D-20 | Letak kuota di app host dan di app worker; nama EN dan ID | host: sidebar 5 butir (`app/Sources/Window.swift:5`), panel pemakaian di bawah papan; worker: tanpa Papan dan Alat |
| D-21 | Letak kuota di web | 4 tab kolom menempel di atas (§8); Mesin di atas tab, Pemakaian dan Sumber di bawah |
| D-22 | Rupa satu jendela kuota: angka saja atau ukuran visual; yang ditonjolkan terpakai atau sisa | provider memberi persen terpakai; satu sumber punya 2 jendela atau lebih |
| D-23 | Cara menulis waktu reset: jam mutlak, hitung mundur, atau keduanya | rentang dari menit sampai 7 hari |
| D-24 | Simbol dan teks untuk hampir habis, habis, perlu login, perlu izin, gagal, dan data lama | token yang ada: `warn`, `fail`, `text2` |
| D-25 | Hierarki saat ada banyak mesin dan sumber: mana yang tampil dulu, mana yang dilipat | di rumah pemilik 2 mesin; Codex 2 jendela; jumlah jendela Claude belum terlihat; dirancang sampai 1 host dan 3 worker (§3) |
| D-26 | Kuota tampil di S2 (menu bar terbuka) atau tidak? | ikon menu bar sudah diputuskan pemilik: kuota tidak tampil di sana, R16 tidak berubah (PRD K23) |
| D-27 | Hubungan visual dengan panel Pemakaian 9router | dua panel berbeda arti, bisa tampil bersamaan |
| D-28 | Letak dan bentuk kartu kesehatan worker; butir mana yang selalu tampil dan mana yang hanya saat lewat ambang | 10 butir per worker (BSD §9.4); S3 sudah menampilkan CPU, RAM, disk per worker |
| D-29 | Letak dan bentuk statistik worker | per worker: jumlah job, berhasil, gagal, jumlah durasi, job terlama, dan satu deret per hari (BSD §9.5); kata dihemat tidak dipakai (PRD K23) |
| D-30 | Kata final tombol, konfirmasi, tiap kondisi AFD §17, dan teks izin Keychain serta aktifkan suhu, EN dan ID | teks di AFD adalah isi, bukan kata final |
| D-31 | Teks pesan Telegram untuk tiap ambang kesehatan, worker tertahan sesudah restart, kuota hampir habis, dan batas tunggu lewat | aturan §8 berlaku; isi tiap pesan di BSD §9.7 |
| D-32 | Mockup dan keadaan yang perlu digambar | 23 kondisi di AFD §17 |
| D-33 | Letak dan bentuk antrean job di app host dan di web; hubungannya dengan kolom Sedang kerja | job antre bukan kartu; di web tampil dengan atau tanpa login; isi per baris di BSD §9.3 |
| D-34 | Rupa baris worker saat memuat lebih dari satu job dan saat ada yang menunggu; angka di ikon menu bar ikut menghitung job antre atau tidak | S1 sekarang: angka = job berjalan (AFD §2); S3 dan web menulis jumlah job saja |
| D-35 | Simbol dan teks hasil kedaluwarsa di Riwayat dan di kartu papan (kolom Macet atau terlewat) | token yang ada: `warn`, `fail`, `text2`; alasan kartu `expired` (BSD §9.3) |
| D-36 | Tidur worker (PRD K25): nama setelan di app worker dan dua pilihannya; tombol pasang aturan dan teks jendela sandi; rupa butir tidur dimatikan di kartu kesehatan; teks dua pesan Telegram; teks enam kondisi baru di AFD §17; EN dan ID | nama kerja penyusun: Tahan tetap bangun saat jadi worker, otomatis atau mati; butir `sleepDisabled` dan `sleepAuto` di BSD §9.4; isi pesan di BSD §9.7; setelan `worker.keepAwake` tetap ada di samping setelan baru (TRD U78) |

| ID | Jawaban desainer (02-12), diringkas penyusun |
|---|---|
| D-20 | Host: butir sidebar baru Quota / Kuota sesudah Papan. Urutan: Ringkasan · Papan · Kuota · Worker · Riwayat · Alat · Pengaturan (7 butir, PRD K24). Angka di butir = jumlah sumber bermasalah, `text2`, pola Papan (§8). Tidak di bawah papan: tempat itu milik panel Pemakaian 9router. App worker: butir yang sama sesudah Ringkasan (Ringkasan · Kuota · Riwayat · Pengaturan), isinya mesin itu saja |
| D-21 | Bagian Kuota model di bawah antrean dan di atas Pemakaian 9router, hanya untuk sesi masuk. Diringkas: sumber yang baik dan sisanya di atas ambang dilipat jadi satu kalimat; yang bermasalah tampil penuh. Tanpa login: satu kalimat kaki bahwa kuota dan kesehatan worker hanya tampil sesudah masuk. Syarat lipat diubah di v1.3.5: sumber dilipat hanya kalau semua jendelanya 30 ke atas (B-5, §19) |
| D-22 | Yang ditonjolkan SISA, dan labelnya selalu menyebut sisa. Batang tipis 6 pt (`raised`, isi `text2`) terisi sebesar sisa. Angka 14 pt semibold dengan digit selebar tetap. Di bawah ambang: angka dan batang `warn` ditambah `exclamationmark.triangle.fill`. Habis: kata Habis `fail` ditambah `xmark.octagon.fill`, batang kosong bergaris `fail`. Bagian WARNA butir ini DIGANTI pemilik lewat PRD K30 (04-12): angka dan isi batang berwarna menurut sisa (§17, D-38); sisanya tetap |
| D-23 | Keduanya, dua baris: jam mutlak, lalu hitung mundur. Reset sesudah hari ini: hari, tanggal, dan jam, lalu hitung mundur dalam hari dan jam (format kata §4). Web memotong baris kedua untuk jendela 7 hari |
| D-24 | Kolom kanan baris sumber = simbol dan teks; keadaan baik kosong. Hampir habis: `exclamationmark.triangle.fill`, `warn`. Habis: `xmark.octagon.fill`, `fail`. Perlu login: `person.crop.circle.badge.exclamationmark`, `warn`. Perlu izin Keychain: `key`, `warn`; tombolnya hanya di Mac tempat butir itu berada. Gagal dibaca: `exclamationmark.circle`, `fail`, dengan jam, sebab, dan angka terakhir `text2`. Data lama: `clock`, `text2`. Membaca: `arrow.triangle.2.circlepath`, `text2`, angka lama tetap, diam saat Reduce Motion. Tanpa CLI, belum dibaca, dan dimatikan: satu kalimat tanpa simbol |
| D-25 | Per mesin, host dulu lalu urutan config; pita kepala mesin memuat gambar perangkat dan jam baca. Per sumber: Codex, Claude, OpenRouter. Jendela dari kiri: 5 jam, 7 hari, 7 hari per model. Worker yang angkanya sama dengan host (login sama) dilipat jadi satu baris yang merujuk host. Tidak ada lipatan lain di app; di web lihat D-21 |
| D-26 | Tidak. Ikon menu bar dan S2 tidak memuat kuota (PRD K23). Ringkasan (S3) mendapat baris masalah saat ada sumber di bawah ambang atau perlu login |
| D-27 | Tempat terpisah: kuota di butirnya sendiri, panel 9router tetap di Papan. Kaki panel kuota menyebut hanya-baca dan bahwa ini bukan Pemakaian 9router. Rupa berbeda: kuota = batang dan persen, 9router = tabel angka |
| D-28 | Butir sidebar baru Workers / Worker, host saja; angka = jumlah worker bermasalah. Satu kartu per worker, yang bermasalah di atas. Kepala: perangkat, nama, keadaan (simbol dan teks), jam cek. Tiap masalah = `FixLine`: simbol `warn`, kalimat, petunjuk. Sepuluh butir selalu tampil dalam kisi 5 × 2 (suhu, baterai, disk bebas, beban, restart terakhir, macOS, app Sidekick, update otomatis, FileVault, terjaga); yang lewat ambang bersegitiga dan nilainya `warn` semibold. Sumber suhu ditulis di bawah nilainya. Worker terkunci: nilai `text2` dan jam data terakhir. Aksi di kaki kartu |
| D-29 | Panel Statistik worker di bawah kartu kesehatan. Kepala menyebut rentang, dan bahwa rentang itu sejauh isi riwayat. Kolom: worker, job, berhasil, gagal (`fail` dan simbol bila > 0), durasi job di worker, job terlama, jam per hari (batang kecil `text2`; hari kosong = garis `line`). Kaki: definisi durasi; kata dihemat tidak dipakai |
| D-30 | Kata final EN dan ID ada di brief. Nama yang mengikat: butir Quota / Kuota dan Workers / Worker; panel Model quota / Kuota model; jendela 5 hours / 5 jam dan 7 days / 7 hari; keadaan kartu Healthy / Sehat, n items to look at / n butir perlu dilihat, Waiting for its password / Menunggu sandi; tombol Check for updates / Periksa update, Update app to <versi>… / Perbarui app ke <versi>…, Allow Keychain… / Izinkan Keychain…, Turn on temperature reading… / Aktifkan pembacaan suhu…; setelan worker Stay awake on power / Tetap bangun saat dicolok; antrean Waiting for a slot / Menunggu giliran; hasil Expired / Kedaluwarsa dan kolom Waited / Antre. Konfirmasi Perbarui app: Batal = tombol bawaan. Tombol mati menyertakan alasannya (§9). Kata tombol Check for updates / Periksa update DIGANTI desainer 04-12: Check macOS updates / Periksa update macOS (D-37c, §19) |
| D-31 | Teks biasa tanpa emoji, baris 1 = keadaan · subjek, paling banyak 4 baris. Baris 1: Kedaluwarsa · <label>; Menunggu sandi · <worker>; Kesehatan · <worker>: <butir>; Kuota hampir habis · <sumber> di <mesin>. Angka kuota di pesan = sisa, sama dengan layar. Isi lengkap dicontohkan untuk kedaluwarsa, menunggu sandi, suhu, disk, dan kuota |
| D-32 | 12 layar digambar, masing-masing terang dan gelap, EN dan ID (48 gambar, mockup v1.3 di luar repo). Ke-23 kondisi AFD §17 dipetakan ke layar itu; statistik kosong dan antrean kosong berupa teks saja, tidak digambar |
| D-33 | Host: panel di Ringkasan sesudah topologi, berisi bagian Berjalan (tabel job) lalu Menunggu giliran dengan kolom urutan, label, perintah, worker yang ditunggu, sejak, dan lama menunggu; kisi kolomnya sama dengan tabel Berjalan. Kosong: satu kalimat. Daftar panjang = baris biasa tanpa batas; halamannya yang bergulir. Web: di tab Kerja di bawah kartu Sedang kerja, sebagai daftar baris, bukan kartu, dengan atau tanpa login. Hanya-baca, tanpa tombol |
| D-34 | Baris worker di S3, S2, dan web: n dari n job · penuh · n menunggu; teks `text` medium bila penuh, `text2` bila tidak; yang belum penuh ditulis tanpa kata penuh. Worker terkunci: tidak menerima job. Angka ikon menu bar = job berjalan saja: job antre tidak dihitung dan S1 tidak berubah. S2 menulis jumlah berjalan dan jumlah di antrean. Angka tab Kerja di web tetap menghitung kartu agen dan job |
| D-35 | Expired / Kedaluwarsa, simbol `clock.badge.xmark`, warna `warn`, bukan `fail` (PRD K24): perintahnya tidak gagal, ia tidak pernah jalan. Riwayat: kolom Lama berisi tanda pisah, kolom baru Antre berisi lama menunggu. Kartu di kolom Macet: baris alasan Kedaluwarsa, jam, dan lama menunggu, berwarna `warn` |

Sisa sesudah brief pertama (pemutus desainer). Ditanyakan di tabel pertama dan belum terjawab di brief pertama.
Semuanya DIJAWAB lewat tambahan brief 02-12; jawabannya diringkas penyusun, kata EN dan ID tetap di brief:
- D-30: kalimat masalah untuk baterai lewat ambang dan untuk restart yang tidak tertahan (`rebooted`); brief memuat
  suhu, disk, update otomatis, versi app, dan tertahan di layar sandi.
  DIJAWAB: keduanya punya simbol, nilai sel, kalimat, dan petunjuk. Angka ambang baterai tidak ditulis di teks,
  karena ambang itu ada di pembaca, bukan di config. `rebooted` hanya satu siklus di `warn[]`: kartu menandainya
  selama itu saja, dan catatan yang tinggal adalah pesan Telegram.
- D-30: kata untuk tingkat suhu dari pembaca (Moderate, Heavy, Trapping, Sleeping, BSD §9.4); brief hanya
  mencontohkan Normal dari pembaca dan perlambatan dari tanda macOS.
  DIJAWAB: tiap tingkat punya kata; nilai sel = kata dan daya, sumbernya tetap di bawah nilai. Moderate berwarna
  `text` dan tanpa kalimat masalah (di bawah ambang); Heavy ke atas dan tanda perlambatan macOS berwarna `warn`
  dengan kalimat sendiri.
- D-31: isi pesan untuk baterai, update otomatis, dan restart (baris 1-nya sudah berpola), dan pesan kuota yang
  menggabungkan dua mesin (TRD §15.3).
  DIJAWAB: isi ketiga pesan itu ada. Pesan kuota gabungan: sisa sama → satu angka; berbeda → angka per mesin; tanpa
  kata akun. Pesan restart benar juga untuk worker yang sempat tertahan di layar sandi, jadi tidak bercabang.

Tidak ditanyakan penyusun di tabel pertama, ternyata perlu untuk membangun, dan tidak ada di brief pertama. DIJAWAB
lewat tambahan brief 02-12:
- Kartu kesehatan untuk worker `off` dan untuk pembaca yang gagal (`state` `off` dan `failed`, BSD §9.4); brief
  menggambar sehat, lewat ambang, dan terkunci.
  DIJAWAB: kartu yang sama untuk empat keadaan (dimatikan, putus, pembaca gagal, belum dibaca), masing-masing
  dengan kepala, kalimat, dan aksi yang mati beralasan; nilai lama berwarna `text2` dengan jam datanya. Urutan
  kartu: terkunci, putus, gagal, ada butir lewat ambang, sehat, belum dibaca, dimatikan. Dimatikan dan belum dibaca
  tidak dihitung di sidebar. Pembaca gagal tidak mengirim Telegram.
- Kalimat peringatan bahwa worker akan tidur bila lid ditutup (PRD K23, AFD A33); brief memuat nilai butir Terjaga
  saja.
  DIJAWAB: ada di sel Terjaga, bukan kalimat masalah: tidak masuk `warn[]`, tidak dihitung, tanpa Telegram. Teksnya
  dipilih app dari `keepAwake` dan `battery`; Mac tanpa baterai punya kata sendiri. Ada kata cadangan kalau T-25
  gagal.
- Label isian Pengaturan host untuk `quota.*`, `workers[].maxJobs`, dan `queue.waitMinutes`; brief memuat setelan
  worker saja.
  DIJAWAB: bagian baru Kuota model sesudah Pemeriksaan dan notifikasi (`quota.auto`, `quota.minutes`,
  `quota.lowPct`, `quota.exclude[]`, kunci OpenRouter), isian Job sekaligus per worker, dan bagian baru Antrean.
  App worker tidak mendapat bagian kuota: di sana `quota.*` diubah lewat CLI.
- Kedaluwarsa ikut dihitung di angka dan saringan gagal Riwayat atau tidak (`app/Sources/Model.swift:138`).
  DIJAWAB: ya, sama dengan terputus dan ditolak; barisnya tetap berkata kedaluwarsa dan berwarna `warn`. Statistik
  worker tidak menghitungnya.

Selisih brief dengan kontrak (temuan penyusun). Diputus desainer lewat tambahan brief 02-12, kecuali dua butir yang
menunggu maintainer:
- Kalimat suhu menyebut sejak kapan; `health` tidak membawa jam mulai per butir (BSD §9.4).
  DIPUTUS: jam mulai dibuang dari kalimat; jam yang tampil = jam cek di kepala kartu dan jam pesan.
- Kalimat tertahan menyebut jam restart; selama worker terkunci jam itu tidak terbaca. Yang ada jam host pertama
  mencatat `locked` (TRD §15.3).
  DIPUTUS: yang ditulis jam terkunci itu, tanpa kata restart; sel Restart terakhir kosong selama terkunci.
- Kartu Macet menulis lama menunggu; `cards[]` tidak membawa `waitMs` (BSD §9.3). Riwayat membawanya.
  DIPUTUS: lama menunggu dibuang dari kartu Macet; tetap di kolom Antre Riwayat.
- Lipatan login sama (D-25): id akun tidak dibawa, jadi tandanya hanya sumber, jendela, dan `resetAt` yang sama.
  Teruji sebagian 02-12 (TRD T-30): sama persis untuk jendela yang sudah berjalan, berbeda beberapa detik untuk
  jendela yang belum mulai.
  DIPUTUS: dilipat hanya kalau sumber, nama jendela, `resetAt`, dan persen tiap jendela sama persis; beda satu
  angka → tampil penuh. Kalimat lipatannya tidak menyebut akun. Akibat (temuan penyusun dari T-30): selama satu
  jendela belum mulai, dua mesin berakun sama tidak dilipat, karena `resetAt` jendela itu berbeda beberapa detik.
- Mockup menulis jumlah inti di bawah beban; `health` tidak membawanya.
  DIMINTA desainer: field jumlah inti di `health`; cadangannya, keterangan di bawah Beban hilang. Belum dibawa CLI
  (BSD §9.4), jadi build memakai cadangan itu. TERBUKA di maintainer.
- Angka ambang di dalam teks (sisa 10%, tunggu 60 mnt) mengikuti `quota.lowPct` dan `queue.waitMinutes`, bukan
  angka tetap.
  DIPUTUS: semua angka ambang di teks diambil dari data; kalimat kedaluwarsa memakai lama tunggu job itu, bukan
  config saat ini. Di build satu angka masih tetap: jeda pembacaan kesehatan 5 menit, yang tidak punya kunci config.
- Tambahan desainer saat menjawab: untuk pembaca gagal diminta pola yang sama dengan worker off, yaitu nilai
  terakhir dan jam sukses terakhirnya. Build membawa nilai terakhir; jam sukses terakhir belum (BSD §9.4). TERBUKA
  di maintainer.

Selisih build dengan mockup (catatan maintainer dari laporan build 02-12, bukan putusan desainer). Pemutus: desainer,
lewat review tangkapan build. Review itu jalan 03-12; putusannya di daftar berikutnya:
- Tangkapan: 44 gambar dari mode demo, terang dan gelap, EN dan ID. Kontras token teks dan status terendah menurut
  laporan build 4,70:1 (belum dicek ulang penyusun).
- Halaman web ditangkap pada lebar 500 px, bukan 390: peramban tanpa layar yang dipakai tidak mau lebih sempit, dan
  menurut laporan halaman yang lama pun terpotong di 390. Desainer lalu menangkapnya sendiri pada 390 dengan alat
  lain dan tidak menemukan elemen yang keluar batas (§7); alat tangkap build tetap 500.
- Kepala antrean di web memakai simbol jam pasir milik halaman, bukan simbol sistem. Tidak disebut di review.
- Kuota: hitungan sumber yang perlu dilihat di kepala tidak menghitung baris yang dilipat. Dicatat desainer sebagai
  selisih yang disengaja, tanpa keberatan.
- Menu bar terbuka: baris worker menjadi lebih tinggi saat teks job dua baris (diterima desainer); kalimat n dari n
  job, penuh, dan n menunggu tidak muat satu baris pada lebar menu (cara patahnya: temuan B-6 di bawah).
- Riwayat: kolom Folder dibuat lentur supaya kolom Antre tidak terpotong.
- Tombol Perbarui app dibangun sesudah tangkapan itu dibuat, dan tombol Buka Pengaturan Sistem berganti cara kerja
  sesudahnya; keduanya belum dinilai desainer.
- Isian kunci OpenRouter di Pengaturan app tidak dibangun; kunci disimpan lewat `sidekick quota set openrouter`
  (BSD §9.7). Brief mengizinkan baris itu hilang kalau tidak dibangun di app.
- Semua kata tidur worker di build memakai nama kerja PRD K25 sampai D-36 dijawab.
- Sesudah PRD K27 (03-12) setelan tidur worker tampil mati sebagai pilihan bawaan (dibangun 03-12, TRD §15.7 butir
  16). Kata di dokumentasi pengguna untuk itu (mati secara bawaan, belum diuji di semua Mac) disusun maintainer,
  bukan dari desainer.
- Pesan tolakan pemasang (TRD §15.7 butir 11, dibangun 03-12) tampil di bawah tombol Aktifkan pembacaan suhu dan
  tombol pasang aturan tidur, dengan warna `fail`. Teksnya disusun maintainer dan hanya berbahasa Inggris; belum
  ada kata desainer dan belum ada terjemahan ID.

Review desainer atas build (03-12; diringkas penyusun dari berkas review di luar repo, ukuran dan kata tetap di
sana). Yang dinilai: 44 tangkapan itu (commit `e167259`, `be4b999`, `62a6451`, `2f00941`), lalu tiga cek ulang:
- Lulus tanpa catatan: Kuota host dan worker (S15), kartu kedaluwarsa di Papan, Pengaturan host dan worker, dan web
  tanpa login. Empat hal yang ditanyakan maintainer dari tangkapan (sidebar kosong, blok gelap di butir terpilih,
  kartu antrean terpotong, abu di worker terkunci) diputus artefak alat tangkap atau lulus, kecuali Folder yang
  terpotong (B-1) dan angka di butir terpilih (B-2).
- Sepuluh temuan, semuanya diperbaiki (`e794185`, `7acbc92`, `f8619a0`; digabung ke `main` 03-12) dan lulus cek ulang:
  B-1 tabel antrean dan tabel Berjalan di Ringkasan memakai grid kolom yang sama (D-33) dan Folder tampil utuh;
  B-2 angka di butir sidebar yang terpilih disembunyikan, label VoiceOver tetap menyebutnya;
  B-3 kabel dan port worker terkunci berwarna `warn`, bukan `fail` (merah tetap untuk tak terjangkau);
  B-4 kalimat kuota EN memakai bentuk kata sifat untuk nama jendela;
  B-5 batang jam per hari di statistik memakai satu skala untuk semua worker;
  B-6 baris job di menu bar patah di pemisah, tanpa tanda pemisah yang menggantung;
  B-7 isi Riwayat menempel di atas dan kanvas mengisi kolom (sudah begitu sebelum v1.3);
  B-8 koma sebelum kata dan di daftar ID, dan kalimat lipatan web menyebut sumber yang sama sekali saja;
  B-9 jam berformat 12 jam tampil utuh di kolom Mulai dan Sejak (menurut desainer lebar di brief hanya muat format
  24 jam: salah ukur di brief);
  B-10 regresi dari bagian B-9 di Riwayat (kolom Antre terpotong), dikembalikan ke lebar semula.
- Putusan akhir desainer: tidak ada temuan terbuka di review itu.
- Diterima desainer sebagai selisih dari mockup: sorotan butir sidebar terpilih dan rupa tombol mati mengikuti
  sistem; disk worker terkunci tampil sebagai tanda kosong, bukan nilai terakhir; kolom lama Riwayat dipertahankan;
  jam di app mengikuti locale macOS dan di web tetap 24 jam; keterangan pesan Telegram terkirim di baris kuota
  tidak ada, karena field datanya tidak ada di kontrak.
- BELUM dinilai desainer, jadi TERBUKA: pesan Telegram v1.3 (tidak ada tangkapannya; TRD §15.7 butir 13); keadaan
  Kuota habis, gagal, sedang membaca, dan kosong; tombol Perbarui app dan aksi update di kartu worker; semua
  tampilan tidur worker (K25, D-36), termasuk setelan dengan bawaan mati (K27); pesan tolakan pemasang. Yang
  dibangun sesudah cek ulang terakhir (perbaikan 03-12 dan bawaan mati) tidak punya tangkapan dan tidak dilihat
  desainer.

D-36 (TERBUKA, pemutus desainer; ditambahkan 02-12 sesudah PRD K25, brief belum memuatnya). Yang dibutuhkan dari
desainer, dengan fakta dari penyusun dan tanpa usulan rupa:
- Kata EN dan ID untuk setelan di app worker dan dua pilihannya. Nama kerja penyusun (PRD K25) bukan kata final.
  Setelan itu berdampingan dengan Stay awake on power / Tetap bangun saat dicolok (D-30), yang tetap ada (TRD U78):
  dua setelan yang mirip harus terbedakan oleh pengguna. Yang satu butuh aturan sudo dan berlaku juga memakai
  baterai; yang lain tanpa sudo dan hanya saat dicolok.
- Tombol pasang aturan, teks yang menjelaskan apa yang dipasang sebelum jendela sandi muncul, dan keadaan setelan
  saat aturan belum dipasang (setelan otomatis tetapi belum bekerja).
- Fakta baru sesudah PRD K27 (03-12): setelan itu mati secara bawaan, jadi keadaan yang pertama dilihat pengguna
  adalah mati, bukan otomatis yang belum bekerja. Di build tombol pasang aturan tampil selama aturan belum ada,
  juga saat setelan mati; teks belum bekerja hanya tampil saat setelan otomatis. Jalan itu belum diuji di Mac
  sungguhan (TRD T-35); apakah dan bagaimana hal itu dikatakan di samping setelan = kata desainer. Yang juga
  butuh kata EN dan ID: pesan tolakan pemasang saat folder tujuannya bukan milik root (TRD §15.7 butir 11).
- Butir tidur dimatikan di kartu kesehatan. Kisi 5 × 2 (D-28) sudah penuh dengan sepuluh butir; ini butir
  kesebelas. Menurut PRD K25 ia masuk `warn[]` selama aktif, jadi dengan aturan D-28 kartu worker yang sedang
  dipegang Sidekick selalu bersegitiga dan bertulis n butir perlu dilihat, dan angka di butir sidebar Worker ikut
  naik. Rupa untuk dua keadaannya, dipegang Sidekick (`sleepAuto` true) dan dipasang di luar Sidekick, diputuskan
  di sini; datanya membedakan keduanya (BSD §9.4).
- Kalimat masalah (`FixLine`) dan petunjuk untuk: tidur dimatikan di luar Sidekick, dan tidur dikembalikan karena
  baterai. Yang kedua bertumpang dengan kalimat baterai lewat ambang yang masih TERBUKA di atas (D-30).
- Dua pesan Telegram (BSD §9.7), menurut pola D-31.
- Enam kondisi baru di AFD §17 (jadi 29, bukan 23 seperti di D-32); belum satu pun digambar.
- Hubungan butir Terjaga (D-28) dengan butir baru: keduanya menjawab pertanyaan yang sama dari dua sumber berbeda.
- Fakta baru sesudah rilis 1.3.1 dan 1.3.2 (04-12). Bawaan setelan itu otomatis lagi sejak 1.3.1, jadi keadaan
  yang pertama dilihat pengguna kembali otomatis yang belum bekerja, bukan mati. Jalan itu teruji di satu MacBook
  Air (TRD §15.8), jadi kalimat belum diuji di Mac sungguhan di atas tidak berlaku lagi. Sejak 1.3.2 tidur yang
  dipegang Sidekick tidak masuk `warn[]`: kartu worker itu tidak lagi bersegitiga dan angka di butir sidebar Worker
  tidak naik karenanya. Yang tersisa untuk diputuskan di butir kisi: rupa sel Terjaga untuk keadaan itu, dan rupa
  butir saat dipasang di luar Sidekick.

## 15. Batas teknis tampilan 1.3.1 sampai v1.3.3 (bukan selera, jangan diubah)
Permukaan baru: panel About (S19, sudah dirilis di 1.3.1) dan pembaruan app (S20, PRD K28, belum dibangun). Acuan
yang tetap berlaku: §3–§5, §7–§9, §11, §13. Yang sudah pasti secara teknis:
- About memakai panel bawaan macOS: nama, ikon, versi dan nomor build, kredit, dan hak cipta. Letak dan rupa
  panelnya milik sistem; yang bisa diatur hanya isi kredit (teks bertautan, rata tengah). Kreditnya disusun
  maintainer mengikuti README, dan satu barisnya tetap berbahasa Inggris di tampilan Indonesia, seperti di README.
  Menurut laporan build ada tangkapan terang dan gelap, EN dan ID, di luar repo. Belum dinilai desainer.
- S2 sekarang punya empat butir di kaki: Buka Sidekick, Segarkan, About Sidekick, Keluar
  (`app/Sources/App.swift:186`–`191` pada `d12986d`); butir About tanpa pintasan papan ketik. K28 menambah butir
  kelima.
- Nama butir menurut K28: Check for Updates… / Periksa Pembaruan…. Tombol di kartu worker sudah bernama Check for
  updates / Periksa update (D-30) dan artinya lain: update macOS di worker, bukan update Sidekick. Keduanya bisa
  terlihat di host pada saat yang sama.
- Isi S20: AFD §19. Delapan belas kondisi di AFD §21 (tujuh belas sebelum PRD K29, yang menambah peran worker) punya tampilan, dan keadaan tidak hanya dibedakan warna.
- Catatan rilis datang dari luar sebagai teks biasa, sampai 2000 karakter, dan hanya berbahasa Inggris. Tidak
  diterjemahkan dan tidak dirender sebagai HTML atau Markdown; tautan di dalamnya tidak bisa diklik.
- Memasang menutup app. Jendela yang menampilkan tahap pemasangan hilang di tengah jalan, dan hasilnya (berhasil,
  atau dibatalkan dan app lama dibuka lagi) baru bisa ditulis sesudah app terbuka kembali.
- Tidak ada jendela sandi di alur ini. Mesin yang tidak bisa menulis ke `/Applications` mendapat teks dan tautan,
  bukan tombol pasang.
- Sesudah PRD K29: app worker tidak punya tombol pasang, hanya pemberitahuan dengan kalimat bahwa host yang menyalin
  versinya (Q54). Di mesin yang CLI di PATH-nya dari repo, tombol pasang ada dengan satu kalimat bahwa CLI itu tidak
  ikut diperbarui (Q47). Selama host menjalankan job, pemasangan menunggu dan bisa dibatalkan (Q52).
- Tombol Pasang mengganti app yang sedang jalan: wajib bisa dibatalkan sebelum mulai, dan bukan tombol bawaan
  Return (pola §9 dan konfirmasi Perbarui app, D-30).
- Kartu worker (D-28): sel Sidekick app sudah menandai versi yang berbeda dari host, dan tombol Perbarui app ke
  <versi>… tetap ada. Yang baru: pembaruan app tertunda dengan sebabnya (sibuk, terkunci, mati) dan sejak kapan
  (BSD §10.4); worker yang lebih baru dari host; `app push` otomatis yang gagal.
- R16 tidak diubah K28: ikon menu bar merah hanya untuk SSD dan tunnel, dan angkanya jumlah job.
- Pesan Telegram mengikuti aturan §8 (teks biasa, paling banyak 4 baris, baris 1 = keadaan · subjek). Isi: BSD §10.5.
- Pembaruan tidak tampil di halaman web.
- Token tidak bertambah. Aksesibilitas seperti §13: kontras teks ≥ 4,5:1, satu elemen VoiceOver per keadaan,
  perubahan ke ada pembaruan dan ke gagal diumumkan, Reduce Motion dihormati. Dua bahasa; tata letak muat teks
  Indonesia yang ±30% lebih panjang.

## 16. [DESAINER] Tampilan 1.3.1 sampai v1.3.3: TERBUKA (D-37)
Sebagian dijawab desainer 04-12 lewat review build 1.3.3 (§19); yang belum dinilai disebut di sana.
Belum ditanyakan ke desainer; brief belum memuatnya. Nama di AFD §19–§21 adalah isi, bukan kata final. Yang
dibutuhkan, dengan fakta dari penyusun dan tanpa usulan rupa.
Urutan kerja sesudah PRD K29 (04-12): D-37 tetap terbuka, tetapi tidak menahan kode. App dibangun lebih dulu dengan
kata dari AFD §19–§21 (EN dan ID disusun maintainer) dan pola komponen yang sudah ada di app, tanpa token, ukuran,
atau komponen baru. Sesudah itu desainer meninjau build dari tangkapan mode demo, terang dan gelap, EN dan ID, dan
temuannya diperbaiki lalu dicek ulang: pola review build v1.3 (§14). Sampai review itu lulus, rupa dan kata yang
dirilis berstatus susunan maintainer, belum dinilai desainer. Apakah rilis v1.3.3 menunggu review itu tidak
disebut K29; di v1.3 review jalan sebelum rilis.
Pola komponen yang ada, sebagai titik berangkat dan bukan arah desainer: baris menu S2 untuk butir baru; lembar di
jendela utama (pola lembar jawab di Papan) untuk S20; baris teks berwarna `warn` atau `fail` yang dipakai kartu
worker untuk sebab dan pembaruan tertunda; isian Pengaturan yang ada; konfirmasi yang bisa dibatalkan sebelum
mulai (pola Perbarui app, D-30).
| ID | Butir | Catatan fakta (bukan usulan) |
|---|---|---|
| D-37a | Letak dan bentuk S20: jendela sendiri, lembar di jendela utama, atau bagian di halaman yang ada | dibuka dari S2; app worker hanya punya Ringkasan, Kuota, Riwayat, Pengaturan (D-20) |
| D-37b | Tanda ada pembaruan di S2, dan apakah ikon menu bar ikut menandainya | R16 tidak diubah K28; usul penyusun di AFD A44: tidak ada jendela yang muncul sendiri |
| D-37c | Kata EN dan ID untuk butir menu, supaya terbedakan dari Check for updates / Periksa update di kartu worker | K28 menyebut Check for Updates… / Periksa Pembaruan…; apakah nama tombol lama perlu diubah = kata desainer |
| D-37d | Rupa catatan rilis: tinggi, gulir, dan potongan untuk teks sampai 2000 karakter berbahasa Inggris | teks biasa dari luar |
| D-37e | Rupa tahap pemasangan, dan tempat hasil ditulis sesudah app terbuka lagi | tahapnya di AFD A46; jendela hilang saat app ditutup |
| D-37f | Kata dan simbol tiap kondisi AFD §21, EN dan ID | 18 kondisi (17 sebelum PRD K29); token yang ada: `warn`, `fail`, `text2` |
| D-37g | Kartu worker: rupa pembaruan tertunda, worker lebih baru dari host, dan `app push` otomatis yang gagal | kisi 5 × 2 (D-28) sudah penuh; D-36 juga menunggu tempat di kartu yang sama |
| D-37h | Label isian Pengaturan untuk pengecekan otomatis dan, di host, penyelarasan worker | kunci di BSD §10.2; keduanya menyala secara bawaan (PRD Q53 dan Q50, K29) |
| D-37i | Teks pesan Telegram versi baru terpasang, termasuk bentuknya bila ada worker tertinggal | pola D-31; semua mesin = host dan worker yang sedang menyala, worker yang tertinggal disebut di pesan itu (PRD Q49, K29) |
| D-37j | Panel About (R92) yang sudah dirilis: isi dan urutan kredit, dan baris yang tetap berbahasa Inggris | disusun maintainer dari README |
| D-37k | Mockup dan keadaan yang perlu digambar | S19, S20, butir S2, kartu worker tertunda |
Jawaban pemilik yang memengaruhi butir di atas (PRD K29): Q47 (kalimat di mesin yang CLI-nya dari repo), Q49 (pesan
menyebut worker yang tertinggal), Q50 (isian penyelarasan di Pengaturan host), Q52 (teks menunggu saat host
menjalankan job), Q54 (app worker hanya memberi tahu). Q55 tidak menambah teks di app: mesin tanpa tukar satu
langkah tetap memasang.

## 17. Batas teknis warna kuota (PRD K30; bukan selera, jangan diubah)
- Keputusan pemilik (PRD K30, 04-12): angka persen dan isi batang tiap jendela kuota berwarna menurut SISA. Ini
  mengganti bagian warna D-22; letak, ukuran, label sisa, dan simbol D-22 sampai D-25 tetap.
- Ambang, sama dengan dashboard kuota 9router (dibaca penyusun dari bundel lokal 0.5.123 pada 04-12: sisa
  dibulatkan, lalu di atas 70 hijau, 30 ke atas kuning, selain itu merah):

  | Sisa (angka yang tampil) | Token | Kata |
  |---|---|---|
  | 71 sampai 100 | `ok` | n% sisa |
  | 30 sampai 70 | `caution` | n% sisa |
  | 1 sampai 29 | `fail` | n% sisa |
  | 0 | `fail` | Habis / Used up (rupa D-22: batang kosong bergaris `fail`) |
  | sumber redup (data lama, gagal dibaca) | `text2` | angka terakhir, tidak berwarna pita |

- Yang diambil dari 9router hanya ambangnya. Warnanya di sana kelas hijau, kuning, dan merah bawaan kerangka CSS
  ditambah bulatan emoji berwarna, dan baris saldo kredit biru; tidak satu pun dipakai di sini.
- Token `ok` dan `caution` baru. `[USUL]` nilai dari penyusun, supaya build bisa jalan; rupa akhir = D-38
  (dijawab 04-12: `caution` terang menjadi `#876000` dan ada `cautionFill`; nilai final di §19):

  | Token | Terang | Gelap |
  |---|---|---|
  | `ok` | `#1E6B34` | `#7FD08A` |
  | `caution` | `#7A5E00` | `#E5C453` |
  | `fail` (yang ada) | `#C2261B` | `#FF7A6B` |

  Kontras, dihitung penyusun dengan rumus WCAG 2.x (bukan diukur dari tangkapan):

  | Token | Terang: `surface` · `canvas` · `raised` | Gelap: `surface` · `canvas` · `raised` |
  |---|---|---|
  | `ok` | 6,22 · 5,75 · 5,25 | 8,77 · 9,64 · 7,32 |
  | `caution` | 5,82 · 5,38 · 4,91 | 9,60 · 10,55 · 8,01 |
  | `fail` | 5,56 · 5,14 · 4,70 | 6,41 · 7,04 · 5,35 |

- Angka persen tampil di atas `surface` (panel Kuota di app, dan panel di web); isi batang di atas `raised`. Angka
  itu 14 pt semibold di app dan 15 px berbobot 600 di web. Teks besar menurut WCAG mulai 24 px, atau sekitar 19 px
  kalau tebal; satu pt layar macOS setara satu px, jadi keduanya teks kecil dan batasnya 4,5:1. Isi batang bukan
  teks dan butuh 3:1 terhadap `raised`.
- Warna tidak boleh menjadi satu-satunya pembawa keadaan (pola §13): angka sisa selalu tertulis, panjang batang
  mengikuti sisa, dan label VoiceOver menyebut persen sisa atau Habis.
- Tanda hampir habis tidak berpindah: ikon `exclamationmark.triangle.fill` dan teks Hampir habis tetap muncul di
  bawah `quota.lowPct` (bawaan 10), dan pesan Telegram memakai angka yang sama. Jadi dengan bawaan itu jendela
  bersisa 10 sampai 29 berwarna `fail` tanpa ikon, dan jendela di bawah 10 berwarna `fail` dengan ikon `warn`
  (sejak review 04-12 ikon di dalam sel ikut warna angkanya, §19 butir B-2).
- Fakta yang perlu diketahui desainer:
  - Kuning yang lolos 4,5:1 di latar terang menjadi gelap. `caution` terang usulan dan `warn` terang (`#A34A00`)
    hampir sama terangnya (1,03:1 satu terhadap yang lain); yang membedakan hanya rona.
  - `ok` dan `fail` hampir sama terangnya (1,12:1 terang, 1,37:1 gelap). Pengguna buta warna merah-hijau
    membedakannya dari angka dan panjang batang, bukan dari warna.
  - `ok` terang usulan berdekatan dengan `accent` (`#2B6B66`), yang dipakai untuk tautan dan worker yang menyala.
  - Sebelum K30 keadaan baik tidak berwarna (D-24: keadaan baik kosong). Sesudah K30 halaman yang sehat memuat
    hijau di tiap jendela.
- Ringkasan dan menu bar tidak memuat batang atau angka per jendela (PRD Q56). Web melipat sumber yang baik
  (D-21), jadi sebagian jendela berwarna tidak tampil di sana (PRD Q57).

## 18. [DESAINER] Warna kuota: TERBUKA (D-38)
Dijawab desainer 04-12 lewat review build 1.3.3; putusan tiap butir di §19. Teks di bawah keadaan sebelum itu.
Belum ditanyakan ke desainer. Urutan kerja menurut PRD K30: build boleh jalan dengan token usulan di §17, lalu
desainer meninjaunya dari tangkapan (pola review build v1.3, §14), bersama review D-37 kalau jadwalnya sama.
Sampai review itu lulus, nilai token berstatus usulan maintainer.
| ID | Butir | Catatan fakta (bukan usulan) |
|---|---|---|
| D-38a | Nilai `ok` dan `caution`, terang dan gelap, dan tempatnya di tabel token §4 | usulan dan kontrasnya di §17; batas 4,5:1 untuk angka, 3:1 untuk isi batang |
| D-38b | Apakah angka dan isi batang memakai nilai yang sama | K30 menyebut satu token untuk keduanya; isi batang hanya butuh 3:1, jadi boleh lebih terang daripada angka |
| D-38c | `caution` berdampingan dengan `warn` di layar yang sama | baris keadaan D-24 dan ikon hampir habis memakai `warn`; di latar terang keduanya dekat |
| D-38d | Ikon hampir habis `warn` di samping angka `fail`, dan jendela `fail` tanpa ikon | terjadi pada sisa di bawah `quota.lowPct` dan pada sisa 10 sampai 29 |
| D-38e | Hijau untuk keadaan baik | sebelum K30 keadaan baik tidak berwarna; keputusan warna = pemilik (K30), rupanya = desainer |
| D-38f | Lipatan sumber yang baik di web (D-21) sesudah ada warna | PRD Q57; worker bersisa 10 sampai 29 terlipat |
| D-38g | Tangkapan yang dinilai | app host, app worker, dan web; terang dan gelap; EN dan ID; tiga pita, habis, dan redup (TRD T-41) |

## 19. [DESAINER] Review build 1.3.3 (04-12): D-38 dijawab, D-37 sebagian; TERBUKA: D-39
Diringkas penyusun dari berkas review desainer di luar repo; ukuran dan kata tetap di sana. Yang dinilai: 30
tangkapan build 1.3.3 (S15 kuota host, S20 pembaruan, memasang, dan worker, S2 menu, S6 Pengaturan host, S9 web
masuk dan tanpa login; terang dan gelap, EN dan ID). Nomor B-n di bagian ini milik review 1.3.3; B-1 sampai B-10
di §14 adalah review build v1.3 dan tidak sama.

Putusan D-38 (mengisi §18):
| Butir | Putusan desainer |
|---|---|
| D-38a | `ok` tetap. `caution` terang BERUBAH (B-1). Semua nilai gelap tetap |
| D-38b | Gelap: angka dan isi batang sama. Terang: isi batang lebih terang dari angka, lewat token baru `cautionFill` (cukup 3:1) |
| D-38c | Lolos dengan nilai baru. `warn` selalu punya ikon dan kata |
| D-38d | Ikon di dalam sel ikut warna angkanya (`fail`). Teks baris Hampir habis tetap `warn` (B-2) |
| D-38e | Diterima. Hijau `#1E6B34` terbedakan dari `accent` `#2B6B66` |
| D-38f | Lipatan web diubah, boleh menyusul (B-5) |
| D-38g | Dinilai: app host, app worker, web; terang dan gelap; EN dan ID. Habis (0%) belum tertangkap saat itu |

Nilai final (mengganti tabel `[USUL]` di §17). Kontras dari review; baris `caution` terang dan `cautionFill`
terang dihitung ulang penyusun dengan rumus yang sama dan cocok:
| Token | Terang | Kontras terang: `surface` · `canvas` · `raised` | Gelap | Kontras gelap: `surface` · `raised` |
|---|---|---|---|---|
| `ok` | `#1E6B34` (tetap) | 6,22 · 5,75 · 5,25 | `#7FD08A` (tetap) | 8,77 · 7,32 |
| `caution` (angka) | `#876000` (dari `#7A5E00`) | 5,39 · 4,98 · 4,55 | `#E5C453` (tetap) | 9,60 · 8,01 |
| `cautionFill` (isi batang, baru) | `#A27A00` | 3,75 · 3,47 · 3,17 (bukan teks, batas 3:1) | `#E5C453` | 9,60 · 8,01 |
| `fail` | `#C2261B` (tetap) | 5,56 · 5,14 · 4,70 | `#FF7A6B` (tetap) | 6,41 · 5,35 |

Tempat di tabel token §4: sesudah `fail`, berurutan `ok`, `caution`, `cautionFill` (hanya untuk isi batang).
Alasan desainer: kuning yang lolos 4,5:1 di latar terang pasti gelap, dan yang membuatnya terbaca zaitun adalah
isi batang, yang luasnya terbesar; batang cukup 3:1, jadi dibuat emas, dan angkanya digeser sedikit lebih hangat.

Putusan D-37 (mengisi §16):
- D-37a, D-37d, D-37h: rupa build diterima.
- D-37b: tanda pembaruan = teks versi tersedia di kolom pintasan, `text2`; ikon menu bar tidak ikut. Diterima.
- D-37c: butir menu tetap Check for Updates… / Periksa Pembaruan…. Tombol kartu worker DIUBAH (B-4): Check macOS
  updates / Periksa update macOS; label VoiceOver Check macOS updates on <nama> / Periksa update macOS di <nama>.
  Ini mengganti kata tombol itu di D-30.
- D-37f: kata tiap keadaan S20 diterima, kecuali tahap pemasangan (B-3).
- D-37e (hasil sesudah app terbuka lagi), D-37i (pesan Telegram), D-37j (About): tidak ada tangkapannya, belum
  dinilai. D-37g dan D-37k tidak disebut di review.

Temuan wajib, diperbaiki di 1.3.3 (`4430799`). Tangkapan cek ulang sudah dibuat; hasil cek ulang desainer tidak
tertulis di berkas review yang dibaca penyusun:
- B-1 `caution` terang dan `cautionFill`: nilai di tabel di atas, di app dan web.
- B-2 ikon di dalam sel jendela memakai warna angkanya; status baris Hampir habis tetap `warn`.
- B-3 baris tahap di S20 tidak lagi teks CLI mentah. Kata final: Downloading Sidekick <versi>… / Mengunduh
  Sidekick <versi>…; Download is intact. / Unduhan utuh.; App checked. / App sudah diperiksa.; Waiting for 1 job
  to finish. Installing starts by itself after that. (jamak: <n> jobs) / Menunggu <n> job selesai. Sesudah itu
  pemasangan mulai sendiri. Petunjuk `--force` tidak tampil di app. Baris yang tidak dikenal tampil apa adanya.
- B-4 kata tombol kartu worker (D-37c).

Temuan yang ditunda dari 1.3.3 dan masuk v1.3.5 (PRD R121). Review menulis boleh menyusul di 1.3.4; rilis 1.3.4
tidak memuatnya. Kata dan nilai dari review:
| ID | Layar | Temuan | Perbaikan |
|---|---|---|---|
| B-5 | S9 web (D-38f, PRD Q57) | Worker bersisa 10 sampai 29, merah di app, dilipat ke kalimat semua di atas 10%, jadi merahnya hilang di HP | Sumber dilipat hanya kalau semua jendelanya 30 ke atas. Kalimat lipatan memakai angka yang lebih besar di antara `quota.lowPct` dan 30: "…: all above 30%." / "…: semua di atas 30%." |
| B-6 | S20, ada pembaruan | Check now / Periksa sekarang tampil di samping Pasang… walau versi baru sudah ditemukan | Disembunyikan kalau ada versi baru dan tanpa galat; tetap tampil di keadaan galat dan sudah terbaru |
| B-7 | S6 dan S20 worker | Perintah `sidekick update` tertulis sebagai prosa; huruf kecil di tengah kalimat terbaca salah ketik | Ditulis sebagai kode (SF Mono), EN dan ID |
| B-8 | S9 web | Pita perangkat mulai di x 158 sampai 168, isi kartu di x 60: gambar perangkat 88 px memuat ruang kosong di kiri. Sudah ada sejak v1.3, bukan regresi | Review tidak menulis nilai perbaikannya (D-39d) |
| B-9 | S20, tidak bisa mengganti app | Tautan Download / Unduh memakai biru sistem (terukur `#094FD1`), satu-satunya biru di app, padahal itu aksi utama keadaan itu | Tombol prominent (pola Pasang…), atau paling sedikit warna `accent` |
| B-10 | S16 kartu worker | Kepala kartu menulis 4 butir perlu dilihat padahal ada 5 baris oranye: baris pembaruan tertunda tidak dihitung | Tertunda menyelesaikan diri sendiri: warna `text2`, tetap tidak dihitung. Gagal: tetap `fail` dan ikut dihitung |

Bukan temuan menurut review: elipsis Pasang… sudah benar; sidebar kosong = artefak alat tangkap; catatan rilis
berbahasa Inggris sesuai §15; label mono dan nilai stepper di S6 = pola lama v1.3.

TERBUKA D-39 (PRD K31; belum ditanyakan ke desainer). Urutan kerja seperti D-37: kode boleh jalan dengan kata
kerja di AFD §23, lalu desainer meninjau build (TRD T-47). Fakta dari penyusun, tanpa usulan rupa:
K32 (05-12): PRD Q58 sampai Q65 dijawab dengan usulnya, sebagai keputusan maintainer atas izin umum pemilik,
bukan jawaban pemilik per butir. D-39 tidak ikut dijawab dan tetap terbuka dengan urutan kerja yang sama. Dua
jawaban membawa kata baru: Q59 (butir g, sekarang berlaku) dan Q63 (butir i, baru).
K33 (05-12, v1.3.6; PRD §42): worker yang ditidurkan sesudah job tampil dengan teks yang sudah ada (tak
terjangkau; sel Terjaga berisi nilai terakhir). Tidak ada kata, warna, atau rupa baru, jadi D-39 tidak bertambah.
K34 (05-12; PRD Q67 dijawab): worker yang ditidurkan karena sebab lain (charger dicabut, baterai rendah, host
tidak terdengar, saklar dimatikan, app ditutup) juga tampil dengan teks yang sudah ada. D-39 tidak bertambah.
| ID | Butir | Catatan fakta |
|---|---|---|
| D-39a | Keterangan setelan tidur worker di S6 worker, EN dan ID | kalimat 1.3.4 menyebut juga saat memakai baterai, yang tidak lagi benar sesudah K31; kata kerja di AFD §23. Nama setelan dan pilihannya tetap D-36, yang masih terbuka |
| D-39b | Teks sel Terjaga di S16 untuk tiga alasan baru: dicolok, ada job di baterai, memakai baterai tanpa job; dan untuk `worker.keepAwake` di baterai dengan job | pola sekarang: satu nilai dan satu keterangan `text2`. Memakai baterai tanpa job bukan peringatan |
| D-39c | Kalimat kepala Kuota yang menjelaskan warna dan ikon (PRD R120) | kalimat itu sebaris dengan judul panel dan teks jam baca; kata kerjanya kira-kira dua kali panjang kalimat 1.3.4. Muat atau tidaknya dalam satu baris belum dilihat penyusun |
| D-39d | B-8: tepi kiri pita perangkat di web | review memberi ukuran, bukan nilai perbaikan |
| D-39e | B-9: tombol prominent atau warna `accent` | review menyebut keduanya; kata kerja di AFD §23 memakai yang pertama |
| D-39f | Baris peringatan `doctor` di S7 (1.3.4): kata Warning / Peringatan, ikon segitiga, warna `caution` | dibangun maintainer di 1.3.4 tanpa arah desainer. `caution` di sini dipakai di luar kuota, di samping `warn` yang juga berikon segitiga |
| D-39g | Teks tambahan kalau PRD Q59 dijawab dengan usulnya: worker tak terjangkau yang keadaan terakhirnya memakai baterai tanpa job | di pesan Telegram dan di kartu S16. K32: Q59 dijawab dengan usulnya, jadi teks ini dibangun; kata kerjanya di AFD §23 (satu kalimat, dipakai di kedua tempat). Di kartu ia berada di baris petunjuk masalah, bukan di sel Terjaga |
| D-39h | Tangkapan yang dinilai | TRD T-47 |
| D-39i | K32 (PRD Q63): teks baris SSD bersama di S2 dan S3 untuk worker berjalur `vpn` yang share-nya tidak ter-mount | sekarang baris itu menulis terputus dengan jam, berwarna `fail`. Kata kerja di AFD §23 memakai `text2` tanpa jam, karena sejak K32 keadaan itu bukan masalah; warna dan kata itu pilihan penyusun, belum dilihat desainer |

## 20. Batas teknis tampilan v1.4 (PRD K35; bukan selera, jangan diubah)
Permukaan baru: blok Mesin (S21) di tab Papan app host dan worker serta di halaman web, tanda kerja berat host,
dan Papan hanya-baca di app worker (S22; halaman web worker memakai tampilan S22 yang sama bila `web.port`
diisi). Isi: AFD §24 sampai §26. Yang sudah pasti secara teknis:
- Blok Mesin selalu ada, juga saat semua kolom kosong. Urutan DATA host-lalu-worker menurut config (sama
  dengan §13); urutan visual/fokus masih USUL untuk D-40, bukan batas teknis final.
- Jumlah worker 1 sampai N, dirancang sampai 3 (AFD §2). Tiap mesin bisa memuat nol sampai `maxJobs` job (paling
  banyak 8); label sampai 80 huruf (`cli/sidekick:70`–`72`), potongan perintah sampai 120 huruf.
- Angka per mesin: beban (desimal), CPU (persen), RAM bebas (persen), slot n dari maks, menunggu. Worker yang
  mati, tak terjangkau, atau terkunci tidak punya angka. Host tidak punya slot dan saklar.
- Web sudah punya bagian Mesin dengan gambar perangkat, jalur, dan n dari maks (D-34); B-8 (D-39d) masih terbuka
  di bagian yang sama. Lebar 360 sampai 430 px (§7), sasaran sentuh 44 × 44 px (§11).
- Tanda kerja berat hanya di baris host, bisa lebih dari satu sekaligus, dan bukan galat: tidak ada yang rusak
  dan tidak ada aksi. Isinya nama program, persen CPU, dan jam.
- Papan di worker memakai data yang sama tanpa tombol. Tidak ada elemen yang tampak bisa diklik tetapi tidak
  berbuat apa-apa: kartu di worker tidak membuka apa pun.
- Data bisa tua: jam data wajib bisa ditulis di blok Mesin dan di kepala Papan worker.
- Kuota, pemakaian, kesehatan, dan statistik tidak ikut ke Papan worker.
- Aksesibilitas seperti §13 dan §15: kontras teks ≥ 4,5:1; keadaan mesin dan tanda kerja berat tidak hanya
  dibedakan warna; di host, tiap mesin satu elemen VoiceOver untuk nama, keadaan, angka, dan jumlah job, TETAPI
  saklar worker tetap kontrol fokus sendiri di luar elemen itu (tidak disatukan dan tidak disembunyikan); di
  worker (hanya-baca) elemen itu boleh memuat seluruh baris karena tidak ada saklar. Tanda kerja berat yang baru
  muncul diumumkan satu kali, perubahan angka tidak; Reduce Motion dihormati. Fokus mengikuti urutan visual
  desainer; blok Mesin lalu kolom hanya USUL, semua saklar wajib terjangkau. Dua bahasa; muat teks ID ±30% lebih panjang.
- Letak, bentuk, urutan visual, dan rupa (termasuk apakah blok Mesin di atas kolom, di samping, atau di lipatan)
  tetap keputusan desainer di D-40a sampai D-40e; yang mengikat hanya isi dan data di AFD §24–§26. Urutan DATA
  host-lalu-worker menurut config bukan keputusan tata letak.
- Token tidak bertambah kecuali desainer memintanya.

## 21. [DESAINER] Tampilan v1.4: D-40 sampai D-43 dan D-39d DIJAWAB (08-12)
Arah desainer 08-12 (spek, kata EN/ID, data contoh, dan 41 mockup di berkas desain v14 di luar
repo). Urutan kerja: arah dulu (IPD T90), lalu bangun, lalu review build (TRD T-49, T-50). Token baru: 0. Kata
final ada di spek desainer dan sudah masuk `Localizable.xcstrings` dan `T` web; kata kerja AFD §25 tidak berlaku lagi
bila berbeda. Istilah: peran host ditulis Mac utama (EN main Mac), peran worker ditulis worker; kata `host` tidak
tampil di blok Mesin dan S22.

Putusan:
| ID | Putusan desainer |
|---|---|
| D-40a | App: blok Mesin di atas empat kolom, sesudah kepala halaman. Satu panel (`surface`, garis `line` 1 pt, radius 8), sel per mesin dipisah garis tegak; sel ke-i selebar dan sejajar kolom papan ke-i; lebih dari 4 mesin turun baris. Kepala \"Machines\" / \"Mesin\" 15 semibold. Sel: gambar (host 36×24; worker = potongan kabel 18 + perangkat 36, saklar `Switch(big)` di kanan), nama 14 semibold, peran 12 `text2` (\"Mac utama\" / \"worker · <jalur> · <latensi>\"), tiga angka Beban · CPU · RAM bebas, slot (bar segmen `accent` + kalimat D-34) atau di host \"<n> agen sedang kerja\", lalu job dan tanda di bawah garis |
| D-40b | Web (S9 dan web worker S22): baris per mesin yang ada; gambar 64×32; nama + \" · Mac utama\"/\" · worker\"; slot kanan (D-34); baris jalur atau keadaan; angka satu kalimat \"beban 5,2 · CPU 78% · RAM bebas 39%\"; job maks 3 + \"+n job lagi di tab Kerja\"; tanda D-41 di dalam baris host. ≥ 640 px dua kolom. Tanpa bar segmen dan TANPA saklar (teks keadaan saja; saklar dari HP = aksi baru, keputusan pemilik) |
| D-40c | Keadaan: menganggur (segmen kosong, \"Tidak ada job\"); penuh (\"2 dari 2 job · penuh\" `text` medium); dimatikan (redup, garis `text2` utuh, \"worker · dimatikan\", \"Tidak menerima job\"); tak terjangkau (redup, garis `fail` bercelah, \"Tak terjangkau sejak <jam>\" `fail` medium); terkunci (redup, garis `warn` bercelah, `lock` + \"Terkunci · menunggu sandi\" `warn` medium, \"Tidak menerima job\"); memuat (\"–\"). \"–\" untuk angka kosong, VoiceOver \"tanpa angka\". Saklar = keinginan pemilik, bukan keadaan |
| D-40d | Sel hanya label + lama (+ \" · otomatis\"); kartu Sedang kerja tetap utuh dan dikelompokkan per mesin; tanpa sorot silang; sel bukan kontrol |
| D-40e | Data mesin > 3 mnt dari `machinesAt`: `clock` + \"Data mesin pukul <jam> · <n> mnt lalu\" 13 medium `warn` di kepala blok (web: di bawah judul bagian). Angka tidak diredupkan |
| D-41a | Sel host di bawah garis: `gauge.with.dots.needle.67percent` + \"Kerja berat di luar Sidekick\" 12 semibold `warn`; per program nama SF Mono + \"1,8 inti · sejak <jam>\" `text2` (CPU program ditulis INTI = `cpuPct`/100, 1 desimal). Tanpa tanda: \"Tidak ada kerja berat di luar Sidekick.\"; `watch` mati: \"Laporan latar mati: kerja berat tidak ditandai.\" Bukan galat: tanpa `fail`, tanpa tombol |
| D-41b | Urut CPU terbesar, tampil maks 3, sisanya \"dan <n> program lain: <nama>\". VoiceOver membaca semua; tanda baru diumumkan sekali; perubahan angka tidak |
| D-42a | Di bawah judul Papan worker: `eye` + \"Hanya-baca di worker ini. Jawab kartu dan saklar worker dari Mac utama (<host.title>).\" 13 `text2`. Kepala kanan \"Papan dari Mac utama pukul <jam>\". Web worker: kalimat sama, kaki \"Hanya-baca. Jawab kartu dari Mac utama.\" |
| D-42b | Kartu worker tanpa ikon buka, tanpa tombol, tanpa hover, tanpa cincin fokus, tidak masuk urutan Tab; VoiceOver satu teks per kartu tanpa sifat tombol. Sel Mesin tanpa saklar. Panel \"Menunggu giliran n\" di bawah kolom. Tanpa Kuota, Pemakaian 9router, isi pertanyaan bot |
| D-42c | Kosong: `tray` 28 + \"Belum ada papan dari Mac utama.\" + sebab (`board.toWorkers` mono); berkas rusak = kosong. Data tua > 3 mnt: `clock` + \"Papan dari Mac utama pukul <jam> · <n> mnt lalu\" `warn` medium. Terpotong: catatan `warn` `rectangle.stack.badge.minus` + \"Salinan ini terpotong: …\" |
| D-42d | Sidebar worker: Ringkasan · Papan · Kuota · Riwayat · Pengaturan; tanpa angka di samping Papan |
| D-42e | Angka: Load / Beban, CPU, Memory free / RAM bebas. Job otomatis di Riwayat dan sel Mesin: \" · auto\" / \" · otomatis\" 12 `text2` sesudah label (bukan pil) |
| D-43 | Dinilai: S21 app dan web dengan 1 dan 3 worker, katalog keadaan, S22 app dan web (isi, kosong, terpotong + tua); terang dan gelap, EN dan ID (TRD T-49, T-50) |
| D-39d | B-8 web: gambar mesin 64×32 di semua baris; kabel x 2–26, perangkat mulai x 28; host tanpa kabel. Ruang kosong kiri 88 px hilang |

Yang belum diputus (pemilik): saklar worker dari halaman web. `/action` hanya answer/resume/close (BSD §8); K35 A
menyebut saklar di halaman web, jadi bila pemilik mau, itu aksi baru di PRD/BSD, bukan rupa. Sampai diputus, web
tanpa saklar. Isi di bawah ini = pertanyaan asli sebelum dijawab, dibiarkan untuk jejak.
Diputus pemilik 08-12 (PRD K37): saklar ADA di web host. Rupa sementara maintainer (tombol teks, e5f15f0) ditolak
review desainer (B-24 sampai B-27) dan diganti **D-44** (`desain/v14/SPEK-SAKLAR-WEB-v14.md`): `button role=switch`
38×22 di kolom gambar baris worker, `aria-checked` = keinginan pemilik (off hanya bila `switch` off DAN `reason`
manual), dialog "Lepas <nama>?" untuk melepas, ambil langsung, hasil di banner `role=status`; 0 token baru; hanya
saat sesi masuk, bukan halaman worker atau salinan hanya-baca.
| ID | Butir | Catatan fakta (bukan usulan) |
|---|---|---|
| D-40a | Letak dan bentuk blok Mesin di tab Papan app | sekarang tab itu langsung empat kolom; mesin hanya muncul sebagai kepala kelompok di kolom Sedang kerja dan di halaman Ringkasan (topologi) |
| D-40b | Blok Mesin di web: tempat angka dan job di bagian yang sudah ada, termasuk halaman web worker (S22) | bagian itu sekarang dua baris teks per mesin dengan gambar perangkat |
| D-40c | Rupa mesin menganggur, mati, tak terjangkau, terkunci, dan penuh | teks yang ada: D-34 dan §8 |
| D-40d | Rupa daftar job per mesin dan hubungannya dengan kartu yang sama di kolom Sedang kerja | job Sidekick akan tampil di dua tempat |
| D-40e | Jam data saat angka tua | ambang 3 menit, sama dengan web sekarang |
| D-41a | Tanda kerja berat di baris host: simbol, warna, kata | bukan galat; token yang ada `warn`, `caution`, `text2` |
| D-41b | Lebih dari satu tanda sekaligus | jumlahnya tidak dibatasi data |
| D-42a | Kalimat hanya-baca di Papan worker dan letaknya, EN dan ID | kata kerja di AFD §25 |
| D-42b | Rupa kartu yang tidak bisa dibuka dan tidak punya tombol | di host kartu yang sama bisa diklik |
| D-42c | Keadaan kosong, data tua, dan salinan terpotong di Papan worker | sebab dan batas cache di AFD §26; tanda truncation A56 |
| D-42d | Nama dan urutan butir Papan di sidebar app worker | sidebar worker sekarang: Ringkasan, Kuota, Riwayat, Pengaturan (D-20) |
| D-42e | Kata EN dan ID untuk angka mesin dan tanda otomatis di Riwayat | kata kerja di AFD §25 |
| D-43 | Mockup dan tangkapan yang dinilai | S21 di app dan web dengan 1 dan 3 worker; S22; terang dan gelap, EN dan ID (TRD T-49, T-50) |

Isi yang boleh tampil di papan worker sudah dibatasi pemilik (K36 Q71): kartu dengan judul, blok Mesin, dan
antrean; tanpa isi pertanyaan bot, aksi, kuota, dan pemakaian. Letak, urutan, rupa, dan kata tetap milik desainer
di D-40 sampai D-43; desainer tidak menambah data baru di luar batas itu tanpa keputusan pemilik.

Temuan review build 08-12 (desainer, t_e07b6130, putusan REVISI; diperbaiki 08-12, menunggu cek ulang desainer):
| ID | Temuan | Perbaikan |
|---|---|---|
| B-20 | Memuat (`machinesAt` kosong) menulis "Tidak ada job" dan tanda kerja berat sebelum mesin dibaca | app `Machines.swift` dan web `machineRow`: bagian job, "Tidak ada job Sidekick", dan tanda hanya bila `machinesAt` ada |
| B-21 | Sel cadangan dari `workers[]` tanpa `switch`/`reason`/`path` | `Board.W` mendekode tiga kolom itu dan meneruskannya ke sel |
| B-22 | Tanda kerja berat baru tidak diumumkan (D-41b) | app: `Store.board` mengumumkan sekali per nama baru; web: `#live`. Baca pertama dan perubahan angka diam |
| B-23 | 320 px: jalur menabrak slot, kalimat angka patah di tengah frasa | di bawah 360 px slot di baris sendiri, rata kiri; spasi tak putus di dalam frasa angka |
| B-24..B-27 | Saklar web tombol teks tanpa konfirmasi, keadaan dari `switch` saja, kata gagal milik jawaban kartu | saklar D-44 |
Nomor berikutnya B-28.

D-45 (08-12, desainer, spek rupa "buka di HP" di folder desain bersama, di luar repo; PRD K38, U126): baris
Halaman HP menggantikan FixLine `tailscale serve` di Pengaturan; lembar 520 pt dengan lima keadaan; QR CoreImage
koreksi M, 5 pt per modul, ubin putih di kedua tema, garis `line` hanya terang; baris salin bukan TextField; 0 token
baru, 19 string EN/ID dari spek. D-45d (login.sub web "Mac host" → "Mac utama", "host Mac" → "main Mac") disetujui
maintainer dan diterapkan. Dibangun 08-12 (`app/Sources/Phone.swift`); 17 tangkapan build
di folder review bersama (di luar repo); QR di 5 PNG siap terbaca Vision.

## 22. D-46: Catatan kepadatan sesi di papan host (U128)
- Pakai pola catatan papan yang ada, dengan token, tipografi, dan kontrol tautan yang sudah dipakai. Bagian ini
  membantu pemilik membaca daftar tanpa menyamakan sesi panjang dengan gangguan. Tidak ada token, kartu, peran,
  halaman, ikon status per sesi, warna per profil, atau notifikasi baru. Tidak mengubah hitungan kartu.
- Satu baris per sesi dari BSD §12.7: profil, nama sesi bila ada, jumlah pesan. `Sesi Hermes panjang` /
  `Long Hermes sessions` adalah judul bagian. Pakai satuan `pesan`/`messages`, bukan label konteks penuh.
  Jangan menambah top-20 di tampilan atau tombol untuk membuka daftar sisanya.
- Tampilkan profil dan nama sebagai teks. Gunakan kontrol `Telegram` yang ada hanya bila tautan asli lolos
  pemeriksaan TRD §19.9. Tanpa tautan, baris tetap terbaca dan tidak dapat diklik. Pertahankan pola fokus keyboard,
  label pembaca layar, dan tampilan sempit papan; jika perlu ringkas nama, utamakan profil dan hitungan.
- Sembunyikan bagian saat daftar kosong, di worker, dan di web tanpa login. Alur lengkap: AFD S24.
- Status: diimplementasikan 09-12 (`t_c84abc82`) dengan pola catatan papan: judul bagian, satu baris penjelas
  singkat bahwa hitungan pesan bukan ukuran konteks model, lalu satu baris per sesi berikon jam. Tidak ada
  komponen, letak, hierarki, atau perilaku responsif baru. Review Leo belum tersedia karena limit handoff, jadi
  rupa ini belum disahkan Leo; perubahan rupa substantif berikutnya tetap menunggu review itu.
- Jejak: PRD K40/U128/AC109, TRD §19.9/T-56 (dijalankan 09-12), BSD §12.7, IPD T105.

## 23. D-47: Konfirmasi kembali ke versi lama (U129)

- Pakai pola dialog konfirmasi dan pola tombol sekunder yang sudah ada di Pengaturan; tidak ada tombol merah
  destruktif baru, ikon peringatan, atau spanduk tetap. Undo menghapus app yang lebih baru, bukan data, jadi nadanya
  tenang: satu kalimat isi (app ditutup dan dibuka lagi versi lama, app baru dihapus) dan dua pilihan `Go back` /
  batal.
- Tombol `Back to the old version…` hanya muncul saat `.old` ada dan hanya di host. Jangan tampilkan tombol mati
  atau keterangan "tidak tersedia"; ketiadaan tombol sudah cukup.
- Progres memakai pembaca tahap yang sama dengan pasang (`Going back…`), bukan dialog progres kedua. Hasil memakai
  baris hasil/catatan yang ada; tidak ada notifikasi sistem baru.
- Label dan dialog diterjemahkan (ID) lewat jalur string yang ada; jangan menambah string Inggris di dalam kode.
- Jejak: PRD U129/AC110, TRD §19.10/T-57, BSD §12.8, AFD S25, IPD T106.

## 24. D-48: Ikon Dock dan pembukaan ulang (U131)

- Sidekick tampil sebagai app biasa di Dock dan Cmd-Tab, dengan ikon menu bar tetap. Tidak ada lencana angka,
  menu Dock tambahan, atau jendela pembuka saat login; peluncuran tetap tanpa jendela.
- Klik ikon Dock atau `open` kedua saat tidak ada jendela membuka Ringkasan — satu-satunya jendela yang sudah ada.
  Jangan menambah halaman Ringkasan kedua atau mengubah ukuran jendela.
- Rupa ikon mengikuti aset yang sudah disahkan (sumber sama dengan ikon menu bar); perubahan rupa ikon berikutnya
  menunggu review Leo seperti bagian lain.
- Kebijakan ini berlaku untuk semua peran, termasuk worker. Bila worker perlu menu-bar saja, itu kunci config baru —
  bukan perilaku bawaan yang berbeda diam-diam.
- Jejak: PRD U131/AC112, TRD §19.10/T-57.05, BSD §12.9, AFD S25, IPD T106.

## 25. D-49: Satu papan untuk iPad dan desktop; Segarkan yang terlihat bekerja (U132, U133)

- Tata letak lebar bukan "mode desktop": tidak ada tombol pengalih, tidak ada preferensi tersimpan, tidak ada
  parameter URL. Lebar layar adalah satu-satunya penentu, jadi tidak ada keadaan yang bisa tertinggal atau saling
  bertentangan. Ponsel tetap mendapat tab karena empat kolom selebar ±90 px tidak terbaca.
- Di layar lebar kolom memakai latar dan garis yang sama seperti sekarang; tidak ada warna, ikon, atau kerangka
  baru. Jarak antar kolom 16 px supaya empat kolom muat di lebar 1280 px tanpa mengubah ukuran huruf.
- Segarkan tidak menambah spanduk "sedang memuat" atau pesan "selesai". Yang berubah hanya datanya, dan ia boleh
  berbeda dari tampilan sebelumnya — itu memang tujuannya. Tombolnya duduk di toolbar jendela bersama judul halaman
  yang sudah ada; tidak ada tombol kedua di halaman.
- U134 (umpan balik Segarkan): roda berputar memakai `ProgressView` bawaan di tempat tombol, tanpa teks baru; baris
  `Dicek HH:MM` memakai kunci yang sudah ada, tinggi 12 pt, kapsul `raised` bergaris `line`, muncul di tengah-atas
  isi jendela dan hilang sendiri. Tidak ada dialog, bunyi, spanduk tetap, atau notifikasi sistem. Percobaan kedua
  saat masih bekerja diabaikan, bukan diantrekan.
- U136: aksi khusus halaman (mis. `Compare again` di Alat) ditaruh di baris judul halaman, bukan di toolbar, supaya
  toolbar selalu satu tombol. Labelnya tetap teks + ikon, bukan ikon-saja.
- U135 (satu tombol): jangan menaruh tombol Segarkan di halaman mana pun; toolbar jendela adalah satu-satunya tempat.
  Bila kelak halaman butuh memuat ulang hal yang tidak dicakup tombol jendela, tambahkan ke `refresh(force:)`,
  bukan tombol baru.
- Status: diimplementasikan 10-12; lihat T-58.01/T-58.02 untuk bukti tata letak. Review Leo atas tata letak lebar
  belum ada; kalau ia meminta perubahan rupa, ubah CSS-nya saja tanpa menyentuh semantik.
- Jejak: PRD U132/U133/AC113–AC114, TRD §19.11/T-58, BSD §12.10, AFD S26, IPD T107.

## 26. D-50: Hitungan sub-agent di kartu (U141)
- Teks biasa di baris waktu, pemisah `·` yang sama, warna teks sekunder; tanpa ikon, lencana, atau baris baru,
  supaya tinggi kartu tidak berubah. Bahasa Indonesia tanpa jamak ("8 sub-agent"); Inggris memakai variasi plural
  ("1 sub-agent", "8 sub-agents"). Ikut dibacakan VoiceOver lewat label kartu yang sudah ada.
- 1.4.4: label yang sama dipakai di kartu Kanban, omp, dan Orca; tidak ada rupa baru.
- Status: pilihan maintainer 15-12, belum ditinjau desainer.

## 27. Peringatan pembersihan gagal dan job ditolak (U147, U148; 28-12)
- Tidak ada rupa baru. Butir kesehatan `clean` memakai baris peringatan yang sama dengan butir lain, simbol
  `trash.slash`, dan teks perbaikan berisi perintah. Riwayat memakai baris Ditolak yang ada dengan alasan berbeda.
- Status: pilihan maintainer 28-12, belum ditinjau desainer.
