# AFD — Sidekick

- Pemilik: pemilik proyek · Penyusun: maintainer · Versi 1.3 · 2026-12-01 · Status: draft 1.3; bagian v1.3 (§15–§17): tujuh butir dijawab pemilik 01-12 (PRD K20, K21), rincian `claim` dan batasan job CI disetujui (K22), sembilan butir lagi lewat K23, empat usulan dan dua pilihan desain lewat K24 (02-12), tidur worker lewat K25 (02-12), sumber `claude` di mesin pemilik lewat K26 (02-12), tidur worker mati secara bawaan lewat K27 (03-12), menyala lagi sejak 1.3.1; letak dan rupa: arah desainer 02-12 (DBD §14); bagian 1.3.1 sampai v1.3.3 (§18–§21): pembaruan app lewat K28 (04-12), sepuluh pertanyaannya dijawab lewat K29 (04-12); rupa menunggu DBD D-37, kode boleh jalan lebih dulu (K29); warna kuota menurut sisa lewat K30 (04-12, §22), rupa akhirnya DBD D-38 (dijawab desainer 04-12, DBD §19); susulan 1.3.4 dan v1.3.5 lewat K31 (04-12, §23), kata barunya menunggu DBD D-39; PRD Q58–Q65 dijawab lewat PRD K32 (05-12), alur dan teks tambahannya di §23, D-39 tetap terbuka; v1.3.6 (PRD K33, 05-12): satu langkah di A51, dua kondisi, dan satu catatan status teks di §23, tanpa teks baru; PRD K34 (05-12): langkah itu berlaku untuk setiap pelepasan di baterai dengan lid tertutup, satu kondisi lagi di §23; v1.4 (PRD K35, 07-12): lingkup disetujui pemilik, Q68–Q73 dijawab pemilik 07-12 lewat K36, layar S21 dan S22, alur A55–A59, dan kondisinya di §24–§26 usul penyusun, belum ditinjau, rincian teknis tetap usul penyusun sampai ringkasan disetujui, rupa dan kata menunggu DBD D-40–D-43; usulan yang tidak ditanyakan belum ditinjau pemilik
- Disusun bersama agen LLM (Claude Fable 5.2). Desain visual: DBD.md.

## 1. Peran
- **Host** (Mac utama, satu): melihat semua worker, mengirim job, menyamakan alat.
- **Worker** (Mac kedua): melihat status lokal dan job yang diterima.
- **Bot/CLI**: hanya `sidekick run|switch|check|tools`; tanpa UI.
Peran dipilih sekali di layar pertama; bisa diganti di Pengaturan.

## 2. Layar
| ID | Layar | Isi | Kebutuhan |
|---|---|---|---|
| S1 | Ikon menu bar | Ikon status; merah bila SSD/tunnel gagal; angka = job berjalan | R16 |
| S2 | Menu bar terbuka | Ringkasan R1–R6, tombol R7, "Buka Sidekick" | R1–R7 |
| S3 | Jendela: Ringkasan | Kartu: Worker, Jalur, SSD, Tunnel, Beban; job berjalan | R1–R6 |
| S4 | Jendela: Riwayat | Tabel job, filter (sukses/gagal/fallback), detail log | R8 |
| S5 | Jendela: Alat | Selisih per kategori, daftar kecuali, tombol Samakan + log | R10 |
| S6 | Pengaturan | Daftar worker (tambah/hapus/urutkan, jenis Mac, tag, alias ssh), akar data, share, port, interval, notifikasi, peran | R13, R14, R17 |
| S7 | Penyiapan pertama | Peran → alias ssh (uji) → akar data → port → selesai. Sejak 1.3.4 hasil ceknya bisa memuat baris peringatan (§23) | R13, R110 |

Layar host menampilkan 1–N worker (dirancang sampai 3): tiap worker punya baris/kartu, saklar, dan tautan sendiri
ke host (DBD v0.3). Satu worker = keadaan utama.

## 3. Alur utama
**A1 Lihat status (host).** Login → app jalan (SMAppService) → S1 abu-abu "memeriksa" → siklus pertama ≤ 2 dtk →
hijau/merah. Klik → S2.

**A2 Bawa laptop keluar.** S2 → "Worker keluar" → `sidekick switch off` → S1 menampilkan off; job baru jalan di host.
Pulang → "Worker balik" → `sidekick switch on` → `check` → jalur terdeteksi.

**A3 Bot mengirim job.** `cd <proyek di akar data> && sidekick run <cmd>` → pilih worker (R18) → kunci worker (R19) →
sinkron → jalan → tarik →
bersihkan → baris riwayat. S1 menampilkan angka job selama jalan; notifikasi bila > 60 dtk.

**A4 Samakan alat.** S5 → tampil selisih → "Samakan" → log berjalan di panel → selisih dihitung ulang.

**A5 Penyiapan pertama.** S7 per langkah dengan tombol "Uji": ssh BatchMode ke tiap alias; akar data harus ada
dan bisa ditulis; port diuji `curl`.

## 4. Kondisi
| Kondisi | Tampilan | Pemulihan |
|---|---|---|
| Memeriksa (siklus pertama) | Ikon abu-abu, teks "Memeriksa…" | otomatis |
| Worker off manual | Ikon laptop dicoret, "Off — job jalan di host" | tombol "Worker balik" |
| Worker tak terjangkau | Sama, alasan "tak terjangkau sejak hh:mm" + notifikasi sekali | otomatis saat kembali + "Worker balik" |
| Lewat LAN/VPN, bukan kabel | Jalur oranye + "Cari ulang kabel" | R14 |
| SSD putus | Kartu SSD merah, ikon merah | "Sambung ulang SSD" |
| Tunnel mati | Kartu tunnel merah, ikon merah | "Mulai ulang tunnel" |
| Tidak ada job | "Tidak ada job" abu-abu | — |
| Job gagal | Baris merah di riwayat + notifikasi | buka log |
| Folder di luar akar data | CLI exit 3, pesan "pindahkan ke <akar>" | pengguna pindahkan |
| Semua worker sibuk/off | Job jalan di host; riwayat bertanda fallback + alasan | otomatis |
| Config belum ada | Langsung S7 | — |
| ssh ditolak (kunci) | Kartu Worker merah "ssh ditolak", tautan README bagian kunci | pengguna perbaiki kunci |

## 5. Alur data
- App → `sidekick status --json` (lokal) → JSON status (BSD.md §2) → UI.
- CLI → `jobs.jsonl` (tambah baris mulai, baris selesai) → app membaca ekor berkas tiap siklus.
- Tombol → CLI subprocess → selesai → paksa siklus status.

## 6. Layar tambahan v1.0
| ID | Layar | Isi | Kebutuhan |
|---|---|---|---|
| S8 | Jendela: Papan | Empat kolom: Perlu keputusanmu \| Sedang kerja \| Selesai hari ini \| Macet atau terlewat. Kartu: agen, harness, mesin, sedang apa, sejak kapan. Klik kartu membuka harness asalnya | R32–R35 |
| S9 | Halaman web papan | Isi S8 dalam satu halaman, ditambah keadaan worker dan panel pemakaian. Untuk HP, hanya lewat Tailscale | R36, R37 |
| S10 | Menu mode worker | Job yang sedang dijalankan worker itu: label, perintah, lama | R23 |

S3 menambah lima baris terakhir log job berjalan (R22). S8 dan S9 memakai kolom yang sama supaya pemilik tidak
belajar dua tata letak.

## 7. Alur tambahan v1.0
**A6 Lihat papan.** Menu bar atau S8 → `state/board.json` (kalau `watch` jalan) atau `sidekick board --json` (kalau
tidak) → empat kolom → klik kartu → harness asalnya terbuka. Tidak ada tombol yang menjawab atau menghentikan.

**A7 Notifikasi.** Job mulai → `watch` membaca `jobs.jsonl` → notifikasi macOS (app di host) dan pesan Telegram →
job selesai/gagal → pesan kedua. Job `quiet` (CI) hanya saat gagal. Pukul 21:00 → satu ringkasan harian.

**A8 Samakan alat.** `watch` tiap jam → ada selisih, worker hidup dan tidak terkunci → kunci worker → `tools sync`
dan `files sync` → tercatat sebagai job `sidekick: parity` → lepas kunci.

## 8. Kondisi tambahan v1.0
| Kondisi | Tampilan | Pemulihan |
|---|---|---|
| `watch` tidak jalan | Papan tetap tampil dari `board --json`; S8 menampilkan "laporan latar mati" | tombol pasang `watch` |
| Satu sumber tidak terbaca | Kolom lain tetap terisi; satu baris kecil "sumber X tidak terbaca sejak hh:mm" | otomatis saat berkasnya kembali |
| `board.json` lebih tua dari 3 menit | Halaman web menampilkan jam data terakhir | `watch` memperbarui |
| Telegram belum disetel | Papan dan notifikasi macOS tetap jalan; Pengaturan menampilkan langkah setel | `telegram set`, `telegram link` |
| 9router tidak ada | Panel pemakaian tidak tampil | (tidak perlu) |
| Worker menjalankan job | S10 menampilkan label dan lama; Buka Sidekick di worker tetap bisa | (tidak perlu) |
| Token Telegram ditolak | Pesan "token ditolak" di Pengaturan, tidak ada percobaan ulang berulang | `telegram set` lagi |

## 9. Layar tambahan v1.1 (`clean`)
| ID | Layar | Isi | Kebutuhan |
|---|---|---|---|
| S11 | Jendela: tampilan clean | Satu kartu per mesin (host dan tiap worker): versi Mole, sisa disk dan ambang, bisa dibersihkan otomatis, hanya dilapor, pembersihan terakhir; tombol Periksa dan Bersihkan | R38, R39, R44 |

Letak S11 (tab sendiri atau bagian di Alat) TERBUKA, DBD §10. S5 Alat menampilkan Mole seperti alat lain (R46). S4
Riwayat menampilkan job `sidekick: clean` tanpa perubahan layar. Halaman web (S9) tidak berubah.

## 10. Alur tambahan v1.1
**A9 Periksa.** S11 → Periksa, atau `sidekick clean check [mesin]` → mesin sibuk: lewati dan tampilkan hasil terakhir →
`mo clean --dry-run` di mesin itu → hasil dibagi dua golongan (R40) → ditulis ke `state/clean/<mesin>.json` → kartu
diperbarui. Tidak ada yang dihapus. Untuk host, app menitipkan permintaan ke `watch` (TRD §13.3 U27).

**A10 Bersihkan dengan tangan.** S11 → Bersihkan → lembar konfirmasi menyebut mesin dan ukuran golongan otomatis →
`sidekick clean run <mesin>` → worker: `claim` (terkunci: berhenti, pesan sibuk) → tulis blok daftar lindung →
dry-run → saringan git-ignore → `mo clean` → `release` → sisa disk diukur ulang → kartu dan riwayat diperbarui. Untuk host,
app menitipkan permintaan ke `watch` seperti A9; dari terminal perintahnya jalan langsung.

**A11 Otomatis.** `watch` tiap siklus, per mesin: sisa disk sistem di bawah `thresholdGB` → sudah lewat `minHours`
sejak percobaan terakhir → mesin diam (worker on dan tidak terkunci; host tanpa job berjalan dan beban di bawah batas)
→ A10 tanpa konfirmasi, di latar, berlabel `sidekick: clean`. Telegram hanya bila gagal atau membebaskan ≥ `notifyGB`.
Satu syarat tidak terpenuhi: tidak terjadi apa-apa, dicoba lagi siklus berikut. `clean.auto` mati: A11 tidak jalan.
Gagal di worker (U147): kartu kesehatan worker menampilkan "Pembersihan otomatis gagal" dan perintah untuk melihat
sebabnya tanpa menghapus apa pun (`sidekick clean check <worker>`), sampai satu pembersihan berhasil. Pembersihan
dengan tangan yang juga gagal tidak menghilangkannya.

**A12 Sudah bersih, masih di bawah ambang.** Satu pesan Telegram dan satu notifikasi macOS: sisa disk, berapa yang
dibebaskan, dan ukuran golongan lapor. Tidak diulang selama keadaannya sama (kunci `<mesin>:disk` di
`state/watch/problems`). Pesan yang sama dipakai kalau pembersihan tertahan lebih dari `minHours` karena mesin tidak
pernah diam (PRD Q11).

**A13 Mole tidak ketemu.** `clean check` → `mo` tidak ada → exit 1 → kartu menampilkan Mole belum terpasang. Worker:
tombol pasang menjalankan `sidekick tools sync <worker>`. Host: baris perbaikan `brew install mole` untuk disalin
(Sidekick tidak mengubah host, TRD §10 butir 5). `doctor` FAIL sampai terpasang.

**A14 Hapus golongan lapor dengan tangan (R47, usulan).** `sidekick clean run --all <mesin>` → daftar path dan ukuran
→ pengguna mengetik nama mesin → blok daftar lindung ditulis tanpa pola golongan lapor → `mo purge --yes`. Hanya di
CLI; tidak ada tombol di app sampai PRD Q7 dijawab.

## 11. Kondisi tambahan v1.1
| Kondisi | Tampilan | Pemulihan |
|---|---|---|
| Belum pernah diperiksa (kosong) | Kartu berisi sisa disk dari status dan teks *Belum diperiksa* | tombol Periksa |
| Sedang memeriksa atau membersihkan (memuat) | Indikator kerja di kartu itu saja; tombol kartu itu mati; kartu lain tetap bisa dipakai | otomatis |
| Tidak ada yang bisa dibersihkan | *Tidak ada yang perlu dibersihkan* dan jam periksa | (tidak perlu) |
| Mole belum terpasang | *Mole belum terpasang* dan tombol pasang (worker) atau baris perbaikan (host) | A13 |
| Mesin sibuk | *Sedang menjalankan job, dicoba lagi saat diam*; hasil periksa terakhir tetap tampil | otomatis |
| Worker off atau tak terjangkau | Kartu redup, alasan dan jam seperti S3 | tombol Worker balik |
| Pembersihan gagal atau kena batas waktu (galat) | Baris galat di kartu dengan kode keluar; riwayat merah; Telegram sekali | Bersihkan lagi; otomatis mencoba lagi sesudah `minHours` |
| Pindai tidak tuntas (dry-run keluar 1) | Angka ditandai *sebagian*, dengan jam | Periksa lagi saat mesin lebih longgar |
| Daftar lindung tidak bisa ditulis | Galat *daftar lindung tidak tertulis, tidak ada yang dihapus* | pengguna memperbaiki izin `~/.config/mole` |
| Hasil periksa lebih tua dari 24 jam | Tanggal dan jam periksa ditampilkan | Periksa |
| Sudah dibersihkan, masih di bawah ambang | Peringatan sisa disk dan ukuran golongan lapor | A14, atau pengguna menghapus sendiri |
| `watch` tidak jalan | Kartu tetap menampilkan hasil terakhir dan teks *pembersihan otomatis mati* | tombol pasang `watch` (S8) |

## 12. Layar tambahan v1.2 (aksi papan dan login web)
| ID | Layar | Isi | Kebutuhan |
|---|---|---|---|
| S12 | Form Jawab (app dan web) | Agen, judul, pertanyaan bot utuh (`ask`), kolom jawaban, Kirim, Batal, Buka di Telegram | R49–R52 |
| S13 | Daftar kartu basi (app dan web) | Kartu Hermes Kanban yang diblokir lebih lama dari `board.staleDays`, tertua dulu: umur, pertanyaan, Jawab atau Lanjut, Tutup | R53, R54 |
| S14 | Halaman login web | Nama akun Mac host, sandi, Masuk; pesan salah, terkunci, ditolak | R55–R57 |

S8 dan S9 berubah: kartu yang punya `actions` mendapat tombol; S9 menambah Keluar dan nama akun yang sedang masuk.
Bentuk dan letak S12–S14 TERBUKA (DBD §12). Empat kolom, urutannya, dan kartu sumber lain tidak berubah. A6 tetap
berlaku untuk kartu tanpa `actions`; kalimat terakhirnya (tidak ada tombol yang menjawab) tidak berlaku lagi untuk
kartu Hermes Kanban yang diblokir (PRD §25).

## 13. Alur tambahan v1.2
**A15 Masuk (web).** Buka halaman → `GET /session` → belum ada sesi: S14 → akun dan sandi → `POST /login` → server
mengecek berurutan: datang lewat `tailscale serve`, belum terkunci, nama akun = akun yang menjalankan Sidekick, lalu
`dscl . -authonly` → 204 dan cookie → papan dimuat. Halaman membuang sandi dari memorinya begitu dikirim.

**A16 Keluar dan sesi habis.** Keluar → `POST /logout` → S14. Sesi habis (diam selama `web.sessionMinutes`, lewat 12
jam, atau server mulai ulang) → permintaan berikut dijawab 401 → S14 dengan teks sesi habis. Jawaban yang sedang
diketik tetap ada sesudah masuk lagi; ia hanya disimpan di memori halaman.

**A17 Jawab.** Kartu → Jawab → S12 → ketik → Kirim → tombol mati, indikator berteks → `sidekick board answer` → cek
ulang bahwa tugas masih `blocked` → `hermes kanban comment` → `hermes kanban unblock` → salah satu hasil:
- `ready`: jawaban terkirim dan tugas siap diambil bot. Kartu hilang dari kolomnya pada segaran berikut.
- `todo`: jawaban tercatat, tugas menunggu tugas induknya selesai.
- Gagal sebelum komentar tertulis: tidak ada yang berubah, teks tetap di kolom, Kirim bisa diulang.
- Komentar tertulis tetapi `unblock` gagal: jawaban tercatat, blokir belum terbuka. Lanjut (A20) membukanya tanpa
  menulis komentar kedua.
- Tugas sudah berubah (dijawab atau ditutup di tempat lain): form ditutup, satu baris penjelasan, papan disegarkan.

**A18 Buka di Telegram.** Tombol di kartu atau di S12 → tautan `chat` dibuka (app: lewat sistem; web: tab baru) →
Telegram menampilkan chat bot pemilik tugas dengan nomor tugas di kolom ketik → pemilik melengkapi dan mengirim
sendiri. Sidekick tidak mengirim, tidak mencatat, dan tidak tahu apakah pesannya terkirim atau apa yang dilakukan bot.

**A19 Lihat kartu basi.** S13 → kartu `stale`, tertua dulu, dengan jumlahnya → tiap kartu diputuskan sendiri lewat
A17, A20, atau A21. Tidak ada pilih semua.

**A20 Lanjut.** Kartu Macet yang diblokir, atau kartu yang jawabannya sudah tercatat → Lanjut → `sidekick board
resume` → `hermes kanban unblock` → hasil seperti A17. Pada kartu Perlu keputusanmu yang belum dijawab, Lanjut membuka
S12 (PRD Q26).

**A21 Tutup.** Tutup → konfirmasi menyebut agen, judul, umur, dan bahwa tugas diarsipkan di Hermes tanpa tombol batal
di Sidekick → alasan (boleh kosong) → `sidekick board close` → cek tugas anak → `comment` → `archive` → kartu hilang.
Ada tugas anak yang menunggu: ditolak, tidak ada yang berubah, pesan menyebut jumlah anaknya.

**A22 Dari app.** A17–A21 tanpa login: app memanggil CLI yang sama secara langsung (PRD Q18). Mode demo menampilkan
tombol tetapi tidak menjalankan apa pun.

**A23 Bot bertanya lagi, atau belum mengambil (R63, usulan).** `watch` melihat tugas di `triage`, atau tugas `ready`
yang blokirnya dibuka lebih dari 10 menit lalu → kartu di Macet atau terlewat dengan alasan `triage` atau
`waiting-bot`. Kartu itu hanya bisa dibuka dan Buka di Telegram; aksi lain untuknya di luar v1.2. Tugas `todo` yang
menunggu induknya tidak ditampilkan: induknya sendiri tampil kalau diblokir atau sedang jalan.

## 14. Kondisi tambahan v1.2
| Kondisi | Tampilan | Pemulihan |
|---|---|---|
| Belum masuk | S14; tidak ada isi papan yang dikirim ke browser | masuk |
| Akun atau sandi salah | Satu pesan yang sama untuk keduanya; kolom sandi dikosongkan dan mendapat fokus | coba lagi |
| Terlalu banyak percobaan | Teks terkunci dan sisa waktunya; Masuk mati dengan alasan sebagai teks | menunggu; app dan CLI tetap bisa dipakai |
| Akses ditolak (bukan lewat `tailscale serve`) | Teks: halaman ini hanya bisa dipakai lewat Tailscale | buka alamat `tailscale serve` |
| Sesi habis | S14 dengan teks sesi habis; draf jawaban dipertahankan | masuk lagi |
| `web.login` mati | Halaman seperti v1.0: tanpa login, tanpa tombol aksi, tanpa `ask` | pemilik menyalakan `web.login` |
| CLI `hermes` tidak ketemu | Kartu tanpa tombol aksi dan satu baris kecil bahwa aksi mati; `doctor` FAIL | pasang Hermes Agent |
| Sedang mengirim (memuat) | Indikator berteks di kartu itu; tombolnya mati; kartu lain tetap bisa dipakai | otomatis |
| Jawaban kosong atau lebih dari 2000 karakter | Kirim mati dengan alasan sebagai teks; penghitung karakter | sunting |
| `ask` kosong | Judul tugas dan teks bahwa pertanyaannya tidak tercatat; Jawab tetap bisa | Buka di Telegram |
| Tidak ada kartu basi (kosong) | Teks tidak ada kartu basi | (tidak perlu) |
| Aksi gagal (galat) | Baris galat di kartu dengan kode keluar; draf tetap | Kirim lagi |
| Gagal sebagian | Teks: jawaban tercatat, blokir belum terbuka | Lanjut (A20) |
| Tugas sudah berubah | Form ditutup, satu baris penjelasan, papan disegarkan | (tidak perlu) |
| Tutup ditolak | Pesan dengan jumlah tugas anak yang menunggu | putuskan di Hermes, atau Buka di Telegram |
| Bot tanpa isian di `board.bots` | Tombol Buka di Telegram tidak tampil | isi `board.bots` |
| Ruby atau WEBrick tidak ada, `web.login` menyala | Halaman tidak disajikan (tidak turun ke halaman tanpa login); `doctor` FAIL | (user) pasang Ruby, atau matikan `web.login` |
| `watch` tidak jalan | Halaman web tidak terjangkau; app tetap bisa menjawab | tombol pasang `watch` (S8) |
| Papan lebih tua dari 3 menit | Aksi tetap jalan: CLI mengecek ulang ke Hermes, bukan ke `board.json` | `watch` memperbarui |

## 15. Layar tambahan v1.3 (kuota model dan worker)
| ID | Layar | Isi | Kebutuhan |
|---|---|---|---|
| S15 | Kuota model (app host, app worker, web) | Per mesin, per sumber: paket, tiap jendela (nama, persen, waktu reset; persennya ditampilkan sebagai sisa, DBD D-22; sejak K30 angka dan batangnya berwarna menurut sisa, §22), saldo kredit, keadaan, jam data; di v1.3.5 kalimat kepalanya menjelaskan warna dan ikon (§23) | R64–R73, R83, R84, R106–R108, R120 |
| S16 | Kartu kesehatan worker (app host) | Per worker: tekanan suhu dan sumbernya, baterai dan daya, sisa disk, beban, restart terakhir, versi macOS, versi app, update otomatis, FileVault, terjaga atau tidak, tidur dimatikan atau tidak (R90); butir yang lewat ambang; Periksa update (sejak 1.3.3 tombolnya Periksa update macOS, DBD §19), Perbarui app; sejak v1.3.5 sel Terjaga menyebut alasannya (§23) | R74–R79, R81, R82, R90, R113 |
| S17 | Statistik worker (app host) | Per worker: jam terpakai per hari, job terlama, gagal dan berhasil, jumlah durasi job di worker | R80 |
| S18 | Antrean job (app host, web) | Per job antre: urutan, label atau perintah, worker yang ditunggu, sejak kapan. Per worker: n dari `maxJobs` job berjalan dan jumlah yang menunggu | R78, R85–R87 |

Letak dan bentuk S15–S18: arah desainer 02-12 (DBD §14). Di app host S15 dan S16–S17 masing-masing butir sidebar
sendiri, Kuota dan Worker (PRD K24); di app worker hanya Kuota; S18 ada di Ringkasan dan di tab Kerja halaman web.
S6 Pengaturan menambah `quota.*`, `workers[].maxJobs`, dan
`queue.waitMinutes` di host; di worker `worker.keepAwake`, setelan tidur worker (R89; mati secara bawaan, PRD K27; otomatis lagi sejak 1.3.1, §18)
dengan tombol pasang
aturannya (R91), tombol izin Keychain, dan tombol Aktifkan pembacaan suhu.
S9 menampilkan S15 hanya untuk sesi yang sudah masuk (U53, PRD K23); S18 tampil di S9 dengan atau tanpa
login, seperti kartu Sedang kerja. Kesehatan dan statistik tidak tampil di web. App worker tidak menampilkan S18:
antrean hanya diketahui host. K35 (v1.4) mengganti kalimat terakhir ini: §24.

## 16. Alur tambahan v1.3
**A24 Kuota di host.** `watch` tiap `quota.minutes` → `sidekick quota`, dilepas ke latar → per sumber: login ada di
mesin ini → token belum kedaluwarsa → satu GET ke penerbitnya → hasil ke `state/quota.json` → berkas hasil tiap worker
diambil lewat ssh → `board.json.quota` → S15. Tanpa `watch`, app memanggil `quota --json` selama S15 terlihat.

**A25 Kuota di worker.** App worker tiap `quota.minutes` → `sidekick quota --json` → S15 di worker, dan
`~/.sidekick/quota.json` untuk diambil host. Host tidak pernah membaca login worker.

**A26 Kuota di HP.** Masuk (A15) → `GET /board.json` → S15 di S9. Tanpa `web.login` bagian itu tidak ada.

**A27 Keadaan satu sumber.**
- Ok: persen sisa (DBD D-22) dan waktu reset tiap jendela.
- Hampir habis (sisa satu jendela di bawah `quota.lowPct`, bawaan 10): tanda dan teks, bukan hanya warna; satu
  pesan Telegram (A40).
- Habis (`limited`, atau satu jendela 100%): teks habis dan waktu reset jendela itu.
- Perlu login: teks buka CLI itu sekali. Sidekick tidak membuka CLI dan tidak punya form login.
- Perlu izin: login ada di Keychain dan belum pernah diizinkan → tombol izin (A28).
- Gagal: teks gagal, sebabnya, jam percobaan; angka sukses terakhir tetap tampil dengan jamnya.

**A28 Izinkan Keychain (R66, K23).** Tombol di S15, atau `sidekick quota --keychain` → dialog izin macOS → diizinkan:
`quota.keychain` menyala dan pembacaan berkala ikut membaca butir itu → ditolak: sumber tetap perlu izin.

**A29 Sesudah login ulang.** Pengguna membuka CLI-nya sendiri → CLI itu memperbarui tokennya → pembacaan berikut,
paling lama `quota.minutes` kemudian, kembali ok. Tidak ada yang perlu ditekan di Sidekick. Tidak berlaku di mesin
yang Claude Code-nya masuk tanpa OAuth: di sana membuka CLI tidak menghasilkan token yang bisa dibaca (PRD Q45).
Di mesin seperti itu sumber `claude` dimatikan lewat `quota.exclude[]`, supaya tidak tampil perlu login terus;
begitu di kedua Mac pemilik (PRD K26). Temuan penyusun dari uji 02-12 (TRD T-24): untuk Claude Code, perintah
status login saja tidak memperbarui token yang kedaluwarsa. Apakah membuka CLI tanpa mengirim apa pun cukup belum
diuji, jadi teks buka CLI itu sekali (R72) belum terbukti benar untuk sumber `claude`.

**A30 Kesehatan worker.** `watch` tiap 5 menit → worker on → satu ssh menjalankan pembaca → `state/health/<worker>.json`
→ S16. Butir lewat ambang → satu pesan Telegram; tidak diulang selama keadaannya sama.

**A31 Worker tertahan sesudah restart (R76, K24).** Worker tadinya on → ping menjawab, ssh berkunci ditolak → S16
dan satu pesan: worker menunggu sandi di layarnya → pemilik mengetik sandi di worker → siklus berikut on lagi.
Teruji 02-12 (TRD T-26): worker yang kunci ssh-nya salah sejak awal tidak masuk alur ini. Di build tandanya hanya
ssh yang ditolak sesudah pernah diterima; ping tidak dipakai (TRD §15.7 butir 7).

**A32 Batas job (R78, K20).** `run` atau `claim` → kandidat diurutkan: slot terisi paling sedikit, lalu beban
terendah → slot kosong pertama → jalan. Tiap worker memuat sampai `maxJobs` job (bawaan 2). Semua slot kandidat
terisi → `run`: A37; `claim`: berhenti dengan kode 1 seketika, seperti v1.2 (K21).

**A33 Terjaga tanpa sudo (R77, K24).** App worker dengan `worker.keepAwake` → memegang `caffeinate -s` selama app jalan → S16 menulis
terjaga; ini hanya berlaku saat charger terpasang. Memakai baterai, app tidak jalan, atau setelan mati → S16 menulis worker akan tidur bila lid ditutup. Sejak K31 (v1.3.5): selama ada job di baterai app worker menambah satu penahan, dan teks S16 untuk keadaan itu berubah (§23).
Kalimat K23 tentang tidak ada aturan sudo kedua diganti K25: jalan dengan aturan sudo = A41–A43. Tanpa aturan itu
A33 dan peringatannya saja yang ada. Efek cara ini saat lid tertutup belum terbukti (TRD T-25).

**A34 Aktifkan pembacaan suhu (di worker).** Tombol di app worker → jendela sandi admin macOS → pemasang menaruh
pembaca dan aturan sudo-nya → uji `sudo -n` → S16 menampilkan tekanan suhu dan daya. Batal atau gagal: tetap memakai
tanda perlambatan macOS. Catatan build 03-12 (TRD §15.7 butir 11): kalau folder tujuan pemasang bukan milik root
atau bisa ditulis akun lain, pemasang menolak sebelum menulis apa pun dan sebabnya tampil di bawah tombol.

**A35 Periksa update (R75, K23).** S16 → Periksa update → worker diam → `softwareupdate -l` di worker → daftar tampil → Buka
Pengaturan di worker. Worker sibuk: ditolak dengan teks. Sidekick tidak memasang dan tidak me-restart. Buka
Pengaturan = `sidekick health settings <worker>` (BSD §9.7): panel Software Update terbuka di layar worker, jadi
yang melanjutkan adalah orang di depan worker itu.

**A36 Perbarui app worker (R81, K23).** Versi app worker berbeda dari host → tanda di S16 → Perbarui app →
konfirmasi → worker diam → bundel disalin, bundel lama disimpan → app worker yang sedang jalan ditutup lalu dibuka
lagi (catatan build, TRD U57) → versi dibaca ulang. Bundel lama hanya satu generasi: yang tersimpan selalu bundel
sebelum pembaruan terakhir. Catatan build 03-12: penutupan itu tidak melepas tidur worker yang sedang dipegang
Sidekick (A41); kalau app tidak kembali jalan, tidur dikembalikan (TRD U57).

**A37 Antre (R85, K20, K21).** `run` → semua slot kandidat terisi → tiket di `state/queue/` → S18 dan teks
di terminal pemanggil: menunggu worker mana, urutan ke berapa → slot kosong dan tidak ada tiket lebih tua untuk
worker itu → cek jangkauan → tiket dihapus → job mulai; riwayat mencatat lama tunggu terpisah dari lama job. Job
tidak jalan di host selama masih ada kandidat yang menyala. `clean` dan `parity` tidak antre: worker yang sedang
memegang job atau ditunggu job dilewati sampai siklus berikutnya. Job luar (`claim`, dipakai CI) juga tidak antre:
saat penuh, atau saat slot yang kosong sudah menjadi giliran job antre (K22), pemanggilnya menerima kode 1 dan
memutuskan sendiri; `claim --wait` ikut alur ini atas pilihan pemanggil.

**A38 Batas tunggu lewat (R86, K21).** Antre lebih lama dari `queue.waitMinutes` → perintah tidak dijalankan di
mesin mana pun → riwayat: kedaluwarsa, dengan lama tunggu → satu pesan Telegram → pemanggil menerima kode keluar
(`run` 4, `claim --wait` 1) dan memutuskan sendiri. Pemulihan: jalankan ulang, atau naikkan `maxJobs` atau batas
tunggu.

**A39 Worker hilang selagi antre (R86, K21).** Saklar worker dimatikan (R7) atau worker tak terjangkau → masih
ada kandidat lain yang menyala: job tetap antre untuk kandidat itu, urutannya tidak berubah → tidak ada lagi: `run`
jalan di host bertanda `all-off` seperti job yang datang saat semua worker mati; `claim --wait` berhenti dengan
kode 1. Job yang sudah berjalan di worker itu tidak disentuh (perilaku R7 yang ada). Pemanggil dihentikan selagi
antre (Ctrl-C, batas waktu alat MCP) → tiketnya hilang, giliran berikutnya maju, tidak ada baris riwayat.

**A40 Kuota hampir habis ke Telegram (R88, K20).** `watch` memasukkan kuota ke papan → satu jendela dari sumber yang
ok bersisa di bawah `quota.lowPct` → belum pernah diberitahukan untuk masa reset ini → satu pesan: mesin, sumber,
jendela, sisa, waktu reset → pembacaan berikut dengan keadaan sama: tidak ada pesan → waktu reset lewat → jendela
itu boleh memicu pesan lagi. Sumber gagal, perlu login, atau worker off: tidak ada pesan dari angka lama.

**A41 Tidur worker mengikuti saklar (R89, K25).** Setelan otomatis dan aturan terpasang (A43). Sejak K27 setelan
itu mati secara bawaan (sejak 1.3.1 otomatis lagi, §18): alur ini baru berlaku sesudah pemilik worker memindahnya ke otomatis di Pengaturan app
worker (atau lewat config). Saklar worker
menyala di host → host menulis keadaan saklar ke worker tiap siklus → app worker, tiap siklus: `sidekick awake` →
`disablesleep` 1 → S16 menulis tidur dimatikan, oleh Sidekick. Saklar dimatikan (A2) → host menulis mati → siklus
berikut di worker: `disablesleep` 0. App worker ditutup → `disablesleep` 0 seketika; kecuali ditutup oleh Perbarui
app (A36), yang tidak melepasnya. Setelan dipindah ke mati →
`disablesleep` 0, dan sesudahnya Sidekick tidak menyentuhnya lagi. Job yang sedang jalan di worker berlid tertutup
terputus saat tidur dikembalikan (TRD §15.6). Sejak K31 (v1.3.5): saklar menyala saja tidak cukup; `disablesleep` 1
hanya saat worker dicolok atau selama ada job, dan di baterai tanpa job 0 (A51, §23).

**A42 Pengaman tidur worker (R90, K25).** Tiga butir pertama hanya berlaku selama setelan otomatis dan aturan
terpasang; dengan setelan mati (bawaan, K27) hanya butir keempat.
- Baterai di bawah 20% dan tidak dicolok → siklus itu worker mencatat sebabnya → siklus berikut `disablesleep` 0 →
  host mengirim satu pesan → charger dipasang: `disablesleep` 1 lagi selama saklar masih menyala.
- Host tidak terdengar 10 menit (laptop dibawa pergi, host mati, saklar dimatikan saat worker tak terjangkau) →
  `disablesleep` 0.
- App worker mulai dan `disablesleep` 1 padahal saklar mati (sisa crash, atau dipasang di luar Sidekick) → siklus
  pertama: `disablesleep` 0.
- `disablesleep` 1 selagi bukan Sidekick yang memegangnya (setelan mati, aturan belum dipasang, app worker tidak
  jalan) → S16 menulis tidur dimatikan, di luar Sidekick, dan satu pesan; Sidekick tidak mengubahnya.

**A43 Pasang aturan tidur worker (R91, K25; di worker).** Pengaturan app worker → tombol pasang → jendela sandi
admin macOS → satu berkas aturan dipasang → uji `sudo -n` → setelan otomatis mulai bekerja (A41). Dengan setelan mati
(bawaan, K27) aturan terpasang tetapi tidak dipakai sampai setelan dipindah ke otomatis; urutan keduanya bebas.
Batal atau gagal:
tidak ada berkas, setelan tetap tampil dengan teks aturan belum dipasang, dan worker hanya diperingatkan (A33).
Catatan build (dibaca penyusun di kode): tombol pasang tampil selama aturan belum ada, juga saat setelan mati; teks
belum bekerja hanya tampil saat setelan otomatis. Folder tujuan yang bukan milik root: pemasang menolak (A34).
Mencabut: satu perintah di Terminal worker (IPD, jalan mundur); tombol cabut tidak dibangun di v1.3.

## 17. Kondisi tambahan v1.3
| Kondisi | Tampilan | Pemulihan |
|---|---|---|
| Belum pernah dibaca (kosong) | Teks belum ada data kuota | otomatis pada interval pertama |
| Sedang membaca (memuat) | Indikator berteks di sumber itu saja; angka lama tetap tampil | otomatis |
| Tidak ada sumber di mesin itu | Mesin tampil dengan teks tidak ada CLI yang login | login di CLI |
| Hampir habis | Tanda dan teks sisa; satu Telegram per jendela per reset | menunggu reset |
| Habis | Teks habis dan waktu reset | menunggu reset |
| Perlu login | Teks buka CLI itu sekali. Sumber yang dimatikan lewat `quota.exclude[]` tidak tampil sama sekali, jadi tidak pernah berkeadaan ini (PRD K26) | A29 |
| Perlu izin Keychain | Teks dan tombol izin | A28 |
| Gagal, batas waktu, atau bentuk jawaban berubah (galat) | Teks gagal, sebab, jam; angka terakhir dengan jamnya | otomatis pada interval berikut; rilis baru kalau bentuknya berubah |
| Data lebih tua dari 2 × `quota.minutes` | Jam data ditampilkan di sumber itu | `watch` atau app worker memperbarui |
| Worker off, atau app worker tidak jalan | Kuota worker itu: isi terakhir dengan jamnya, atau teks tidak ada data | Worker balik; buka app di worker |
| `quota.auto` mati | S15 menulis kuota dimatikan | Pengaturan |
| `web.login` mati | S15 tidak ada di web | pemilik menyalakan `web.login` |
| Butir kesehatan lewat ambang | Butir itu bertanda dan berteks; satu Telegram | sesuai butirnya |
| Worker tertahan sesudah restart | Teks menunggu sandi di layar worker | A31 |
| Pembaca suhu belum terpasang | Sumber suhu: tanda perlambatan macOS; tombol aktifkan di app worker | A34 |
| Semua slot worker terisi | Baris worker menulis n dari n job dan jumlah yang menunggu | otomatis saat satu job selesai |
| Antrean kosong | S18 menulis tidak ada job yang menunggu | (tidak perlu) |
| Job antre | S18: urutan, label atau perintah, worker yang ditunggu, sejak kapan; terminal pemanggil menulis hal yang sama | otomatis saat giliran tiba (A37) |
| Batas tunggu lewat (galat) | Riwayat: kedaluwarsa, dengan lama tunggu, berwarna `warn`, bukan `fail` (K24); kartu di kolom Macet atau terlewat; satu Telegram | jalankan ulang; `maxJobs` atau `queue.waitMinutes` di Pengaturan (A38) |
| Worker yang ditunggu mati atau dimatikan | Job tetap antre untuk kandidat lain, atau jalan di host bertanda fallback | A39 |
| Data antrean lebih tua dari 3 menit (web) | Jam data terakhir ditampilkan, seperti papan (§8) | `watch` memperbarui |
| Versi app worker berbeda | Tanda di S16 dengan kedua versi | A36 |
| Statistik kosong | Teks belum ada job di worker dalam rentang itu | (tidak perlu) |
| Aturan tidur worker belum dipasang (K25) | Pengaturan app worker: setelan otomatis dengan teks belum bekerja dan tombol pasang; S16: worker akan tidur bila lid ditutup | A43 |
| Tidur dimatikan oleh Sidekick (saklar menyala) | (sejak 1.3.2 tanpa tanda peringatan, §18) S16: butir tidur dimatikan bertanda dan berteks, dengan keterangan oleh Sidekick selama jadi worker; tanpa Telegram | otomatis saat saklar dimatikan atau app worker ditutup (A41) |
| Tidur dimatikan di luar Sidekick | S16: butir yang sama dengan keterangan bukan oleh Sidekick; satu Telegram | pemilik mengembalikannya di worker; atau setelan otomatis dengan aturan terpasang (A42) |
| Tidur dikembalikan karena baterai | S16: butir baterai bertanda; app worker menulis sebabnya; satu Telegram | pasang charger (A42) |
| Perintah tidur ditolak atau nilainya tidak berubah (galat) | Pengaturan app worker: teks gagal dengan sebabnya; S16: keadaan terakhir yang terbaca | pasang ulang aturan (A43) |
| Setelan tidur worker mati (bawaan di 1.3.0; sejak 1.3.1 pilihan pengguna, §18) | Pengaturan app worker: mati; tombol pasang tetap tampil selama aturan belum ada (catatan build); S16 seperti tanpa aturan | Pengaturan |

## 18. Susulan 1.3.1 dan 1.3.2
Mengganti butir §15–§17 yang disebut; kode pada `d12986d`.
- Layar baru S19 About (R92, 1.3.1), di app host dan worker: nama, ikon, versi dan nomor build, kredit bertautan,
  hak cipta. Dibuka dari butir About Sidekick di S2 (di antara Segarkan dan Keluar) dan dari menu app. Panel
  bawaan macOS, hanya-baca.
- A41 sampai A43: setelan tidur worker sekarang otomatis secara bawaan (1.3.1). Sesudah aturan dipasang (A43) ia
  langsung bekerja tanpa memindah setelan. Baris kondisi Setelan tidur worker mati di §17 kini pilihan pengguna,
  bukan bawaan.
- §17, Tidur dimatikan oleh Sidekick: sejak 1.3.2 butir itu tidak lagi bertanda peringatan dan tidak dihitung
  sebagai butir yang perlu dilihat; sel Terjaga tetap menulis oleh Sidekick. Tidur dimatikan di luar Sidekick
  tidak berubah.
- A36: app worker ditutup → ditunggu sampai prosesnya keluar → dibuka → ditunggu proses baru (1.3.2). Teruji di
  worker 04-12 (TRD §15.8).
- A32: dua job dari folder yang sama di satu worker memakai folder kerja terpisah per slot (1.3.1).

## 19. Layar tambahan v1.3.3 (pembaruan app)
| ID | Layar | Isi | Kebutuhan |
|---|---|---|---|
| S20 | Pembaruan (app host dan app worker) | Versi terpasang, versi baru, tanggal rilis, catatan rilis singkat sebagai teks; Pasang, Nanti, tautan lihat semua rilis; selama memasang: tahap yang sedang jalan; sesudahnya: hasil atau sebab gagal. K29: di app worker tanpa Pasang, dengan kalimat bahwa host yang menyalin versinya (PRD Q54); di mesin yang CLI di PATH-nya dari repo, satu kalimat bahwa CLI itu tidak ikut diperbarui (PRD Q47) | R93–R98, R100, R103, R105 |

Letak dan bentuk S20: DBD D-37, masih terbuka. K29: kode boleh jalan lebih dulu dengan kata di §19–§21 dan pola
komponen yang sudah ada di app; desainer lalu meninjau build (DBD §16). Tambahan di layar yang ada: S2 mendapat
butir Periksa Pembaruan… (R93); S6 Pengaturan mendapat pengecekan otomatis (R95, bawaan menyala, PRD Q53), dan di
host penyelarasan worker (bawaan menyala, PRD Q50); S16 kartu worker menulis
pembaruan app yang tertunda dan sebabnya (R99). Pembaruan tidak tampil di web.

## 20. Alur tambahan v1.3.3
**A44 Periksa otomatis (R93, R95).** Host: `watch` sekali sehari → `sidekick update --check --auto` → satu GET ke
GitHub → `state/update.json`. Tanpa `watch`, dan di worker: app yang memanggilnya. Ada versi lebih baru → tanda di
S2 dan S20 siap dibuka; tidak ada jendela yang muncul sendiri (usul penyusun; D-37). `update.auto` mati → tidak ada
permintaan.

**A45 Periksa atas klik.** S2 → Periksa Pembaruan… → satu GET → sudah terbaru: teks dengan versi dan jam cek → ada
yang baru: S20 → gagal memeriksa: teks sebab dan jam, dan nilai terakhir tetap tampil.

**A46 Pasang (R94, R96–R98).** S20 → Pasang → cek tujuan bisa ditulis → unduh zip dan `SHA256SUMS` → cocokkan
sha256 → periksa bundel → (K29, PRD Q52: selama host menjalankan job `run`, menunggu dengan teks sebabnya; Batal
tersedia) → bundel baru ditukar ke tempatnya dalam satu langkah, bundel lama tersimpan (K29, PRD Q55: di mesin yang
tidak punya tukar satu langkah, dua pemindahan) → app ditutup →
dibuka lagi dengan versi baru. Tiap tahap tampil sebagai teks. Gagal di tahap mana pun sebelum tukar: tidak ada yang berubah, S20 menulis
sebabnya. App baru tidak mau jalan: bundel lama dikembalikan dan dibuka (TRD U86).

**A47 Selaraskan worker (R99).** Host terbarui (K29, PRD Q50: lewat pembaru atau dipasang dengan tangan) → tiap worker: menyala, kosong, dan app-nya lebih tua → `app push`
(A36) tanpa klik → S16 menulis versi baru. Worker sibuk, terkunci, atau mati → S16 menulis pembaruan app tertunda
dan sebabnya → `watch`, sesudah tiap pembacaan kesehatan: coba lagi → sesudah kosong: `app push`. Worker yang
app-nya lebih baru dari host tidak disentuh. Host dan semua worker yang sedang menyala selaras → satu pesan
Telegram yang menyebut worker yang tertinggal (R104; K29, PRD Q49); worker itu diselaraskan saat kembali, tanpa
pesan kedua. Penyelarasan dimatikan di Pengaturan host → tidak ada `app push` tanpa klik; tombol Perbarui app tetap.

**A48 Worker memeriksa sendiri (R100).** App worker → A44 dan A45 seperti di host. K29 (PRD Q54): S20 di worker
hanya memberi tahu, tanpa Pasang, dengan kalimat bahwa host yang menyalin versinya. `sidekick update` di Terminal
worker tetap memasang (A49), untuk worker yang host-nya tidak diperbarui.

**A49 Dari Terminal (R101, R102).** `sidekick update --check` → versi sekarang dan terbaru, kode keluar 0 atau 10.
`sidekick update` → A46 tanpa layar, lalu di host A47. CLI dari repo git → menolak dengan saran `git pull`.
K29 (PRD Q52): ada job `run` → menunggu dengan teks sebabnya; `sidekick update --force` → tidak menunggu.

**A50 Kembali ke versi sebelumnya.** Tidak ada tombol. Dengan tangan: tutup app → hapus `Sidekick.app` → kembalikan
`Sidekick.app.old` ke nama itu → buka (IPD, jalan mundur). Hanya satu generasi.

## 21. Kondisi tambahan v1.3.3
| Kondisi | Tampilan | Pemulihan |
|---|---|---|
| Belum pernah memeriksa (kosong) | S20: teks belum pernah memeriksa, dan tombol periksa | A45, atau otomatis dalam sehari |
| Sedang memeriksa (memuat) | Indikator berteks; nilai terakhir tetap tampil | otomatis |
| Sudah terbaru | Teks versi terpasang adalah yang terbaru, dengan jam cek | (tidak perlu) |
| Ada pembaruan | Tanda di S2; S20 dengan versi, catatan rilis, Pasang, Nanti | A46 |
| Gagal memeriksa (galat) | Teks gagal, sebab, jam; versi terakhir yang diketahui tetap tampil | otomatis pada pengecekan berikut; A45 |
| Pengecekan otomatis mati | Pengaturan menulis mati; butir menu tetap bekerja | Pengaturan |
| Sedang memasang (memuat) | Tahap yang sedang jalan sebagai teks; Pasang mati | menunggu |
| Unduhan gagal atau sha256 tidak cocok (galat) | Teks sebab; app lama tetap jalan | coba lagi; tautan unduh manual |
| Bundel unduhan ditolak pemeriksaan (galat) | Teks sebab (tanda tangan, versi, atau macOS terlalu lama) | tautan semua rilis |
| Tujuan tidak bisa ditulis | Teks: Sidekick tidak bisa mengganti app di mesin ini, dan tautan unduh manual; tanpa jendela sandi | pasang dengan tangan |
| CLI dari repo git | Di Terminal: menolak dengan saran `git pull`. Di app (K29, PRD Q47): Pasang tetap ada, dengan satu kalimat bahwa CLI di PATH tidak ikut diperbarui | `git pull` |
| App baru tidak mau jalan (galat) | App lama dibuka lagi; S20 menulis pembaruan dibatalkan dengan sebabnya | A46 lagi, atau menunggu rilis berikut |
| Host sedang menjalankan job (K29, PRD Q52) | S20: teks menunggu job selesai dengan jumlah job; Batal tersedia; bundel belum berubah | otomatis saat job habis; dari Terminal `sidekick update --force` |
| Peran worker (K29, PRD Q54) | S20 tanpa Pasang: versi baru, catatan rilis, dan kalimat bahwa host yang menyalin versinya | perbarui host (A46, A47); atau `sidekick update` di Terminal worker |
| Worker tertunda | S16: pembaruan app tertunda, sebab (sibuk, terkunci, mati), sejak kapan | otomatis saat worker kosong (A47); tombol Perbarui app |
| `app push` otomatis gagal (galat) | S16: tanda versi berbeda tetap ada, dengan teks gagal | putaran berikut mencoba lagi; tombol Perbarui app |
| Worker lebih baru dari host | S16: kedua versi; tidak ada aksi otomatis | perbarui host (A46) |
| Semua mesin selaras | Satu pesan Telegram; S16 tanpa tanda versi. K29 (PRD Q49): worker yang tidak menyala disebut tertinggal di pesan itu, dan S16-nya tetap menulis tertunda | (tidak perlu); worker tertinggal: otomatis saat kembali |

## 22. Warna kuota menurut sisa (v1.3.3, PRD K30)
Tidak ada layar atau alur baru. Yang berubah: warna angka persen dan isi batang tiap jendela di S15 (Kuota model),
di app host, app worker, dan halaman web (S15 di S9). Pesan tugas K30 menyebut layar ini S19; di dokumen ini S19
adalah About. Letak, ukuran, label sisa, simbol, dan teks keadaan tetap seperti §15–§17 dan DBD D-22 sampai D-25.

| Sisa satu jendela | Angka persen | Isi batang | Yang lain |
|---|---|---|---|
| di atas 70 | `ok` (hijau) | `ok` | tidak berubah |
| 30 sampai 70 | `caution` (kuning) | `caution` | tidak berubah |
| di bawah 30, di atas 0 | `fail` (merah) | `fail` | ikon peringatan hanya kalau sisa di bawah `quota.lowPct` (A27) |
| 0 | kata Habis / Used up, `fail` | kosong, bergaris `fail` | seperti sebelumnya (DBD D-22) |
| sumber redup: data lama, gagal dibaca | `text2` (abu) | `text2` | tidak berubah; berapa pun sisanya |

- Pita dihitung dari angka sisa yang tampil (sudah dibulatkan), jadi angka dan warnanya tidak pernah berselisih.
- Sumber perlu login dan perlu izin tidak punya jendela (BSD §9.2), jadi tidak ada yang diwarnai di sana.
- Saldo kredit (sumber tanpa jendela) tidak diwarnai.
- A27 tidak berubah: hampir habis tetap ditentukan `quota.lowPct`, dengan tanda dan teks; pesan Telegram (A40)
  tidak berubah. Akibatnya dengan bawaan 10 ada jendela merah tanpa tanda (sisa 10 sampai 29): merah berarti
  sisanya sedikit, tanda berarti sudah di bawah ambang pemilik.
- Ringkasan (S3) dan menu bar (S2) tidak berubah (PRD Q56). Lipatan di web tidak berubah (PRD Q57); di v1.3.5 syarat lipatnya diubah menurut arah desainer (B-5, §23).
- Warna bukan satu-satunya pembawa keadaan: angka sisa selalu tertulis, panjang batang mengikuti sisa, dan label
  VoiceOver menyebut persen sisa atau Habis.

Kondisi tambahan:
| Kondisi | Tampilan | Pemulihan |
|---|---|---|
| Sisa di bawah 30 tetapi belum di bawah `quota.lowPct` | Angka dan batang `fail`; tanpa ikon, tanpa teks hampir habis, tanpa pesan | (tidak perlu); menunggu reset |
| `quota.lowPct` diisi di atas 30 | Ikon peringatan di samping angka `caution` atau `ok` | turunkan `quota.lowPct` di Pengaturan |
| Sumber redup dengan angka terakhir | Angka dan batang `text2`, apa pun pitanya | seperti §17 |

## 23. v1.3.4 dan v1.3.5 (PRD §40 dan §41, K31)
Tidak ada layar baru. Teks di bawah isi dan kata kerja penyusun, EN lalu ID; kata final DBD D-39, kecuali butir
B-5 sampai B-10 yang katanya sudah dari desainer (DBD §19). PRD K32 (05-12) menjawab Q58 sampai Q65 dengan
usulnya (keputusan maintainer atas izin umum pemilik, bukan jawaban pemilik per butir); alur dan teks yang berubah
karenanya bertanda K32. D-39 tetap terbuka: kode memakai kata kerja di bawah, lalu desainer meninjau build.

**Susulan 1.3.4.** S7 (Penyiapan), hasil `doctor`: baris peringatan tampil sebagai Warning / Peringatan berwarna
`caution`, dengan perbaikannya; baris itu lulus, jadi tidak menahan tombol Buka Sidekick. Worker tanpa jalur vpn
→ perbaikan `sidekick find-vpn <nama>` (R109, R110).

**A51 Tidur worker menurut daya (R111, R113; mengubah A41).** Setelan otomatis, aturan terpasang, saklar menyala.
Dicolok → `disablesleep` 1 (seperti A41). Kabel dicabut, tanpa job → siklus berikut di worker: `disablesleep` 0 →
lid ditutup: worker tidur. Job tiba selagi worker di baterai dan bangun → siklus berikut: `disablesleep` 1 → lid
boleh ditutup, job jalan terus → job terakhir selesai → siklus berikut: `disablesleep` 0. Baterai di bawah 20%
tanpa charger → A42 butir pertama, juga selagi ada job. Charger dipasang → `disablesleep` 1 lagi.
K33 (v1.3.6, R122) menambah satu langkah: job terakhir selesai dan lid masih tertutup → siklus berikut:
`disablesleep` 0, lalu worker ditidurkan, satu kali. Lid terbuka → tidak ditidurkan, dan tidur seperti biasa saat
lid ditutup. Dicolok → tidak ditidurkan (`disablesleep` tetap 1). Di host worker itu lalu tampil tak terjangkau,
seperti worker lain yang tidur di baterai.
K34 (PRD Q67 dijawab) memperluas langkah itu: tiap kali `disablesleep` kembali 0 selagi worker memakai baterai
dan lid tertutup, worker ditidurkan satu kali. Selain job selesai: charger dicabut tanpa membuka lid, baterai di
bawah 20% (A42 butir pertama, pada siklus pelepasannya), host tidak terdengar 10 menit, saklar dimatikan (A2), dan
app worker ditutup. Lid terbuka atau dicolok → tidak ditidurkan. Job yang masih jalan di worker itu terputus
(A41).

**A52 `run` lewat vpn (R114).** `run` → kandidat terpilih berjalur `vpn` → ukuran folder kirim diukur di host,
tanpa jaringan → di bawah ambang: kirim, jalan di worker, tarik hasil (seperti A3) → tidak di bawah ambang, atau
ukuran tidak terbaca: satu baris pesan, job jalan di host, Riwayat bertanda fallback. Kandidat lain yang bukan
`vpn` tidak dicoba dulu (bawaan aman PRD Q64). Jalur `cable` dan `lan`: tidak ada pengukuran.
K32 (Q64) MENGGANTI kalimat tentang kandidat lain: tidak di bawah ambang → worker itu dilewati → kandidat lain
yang bukan `vpn` dipilih dengan aturan yang ada, tanpa pesan → tidak ada yang tersisa: satu baris pesan, job jalan
di host. Dengan `--on` kandidatnya satu, jadi langsung host (Q60). K32 (Q62): di bawah ambang → kirim → belum
selesai dalam 120 dtk: kiriman dihentikan → folder kerja dibersihkan → satu baris pesan → job jalan di host,
Riwayat bertanda fallback.

**A53 Run terputus (R115).** Kirim gagal → folder kerja dihapus, job jalan di host. `run` diputus selagi job
jalan → proses job di worker dihentikan → hasil sebagian ditarik (PRD Q65) → folder dihapus. Worker tak
terjangkau saat folder tanpa hasil harus dihapus → dicatat di host, dihapus pada kontak berikut. Hasil belum
tertarik → folder disimpan dan pesan menyebut letaknya (seperti sekarang). K32 (Q61): dihapus di alur ini berarti
dibersihkan seperti sesudah job sukses; nama di `syncExclude` ditinggal, jadi folder yang hanya berisi nama itu
boleh tetap ada. K32 (Q65): penarikan hasil sebagian berlaku; tarik gagal → folder disimpan dengan pesan.

**A54 Jalur hilang sesaat (R118).** Perintah apa pun → jalur yang baru saja hidup tidak menjawab → dicoba sekali
lagi dengan batas waktu lebih panjang → menjawab: perintah lanjut, worker tetap `on` → tidak menjawab: worker
`off unreachable` seperti sekarang.

Teks yang berubah:

| Tempat | Sekarang (1.3.4) | Sesudah K31 (kata kerja) |
|---|---|---|
| S6 worker, keterangan setelan tidur | EN: "Automatic: macOS does not sleep, even with the lid closed or on battery, while the host has this Mac switched on as a worker. Back to normal when it is switched off, when Sidekick quits, or below 20% battery." ID: "Otomatis: macOS tidak tidur, juga saat lid ditutup atau pakai baterai, selama host menyalakan Mac ini sebagai worker. Kembali normal saat dimatikan, saat Sidekick ditutup, atau baterai di bawah 20%." | EN: "Automatic: while the host has this Mac switched on as a worker and it is plugged in, macOS does not sleep, even with the lid closed. On battery it sleeps as usual, except while a job is running here. Back to normal when it is switched off, when Sidekick quits, or below 20% battery." ID: "Otomatis: selama host menyalakan Mac ini sebagai worker dan Mac ini dicolok, macOS tidak tidur, juga saat lid ditutup. Di baterai ia tidur seperti biasa, kecuali selama ada job yang jalan di sini. Kembali normal saat dimatikan, saat Sidekick ditutup, atau baterai di bawah 20%." Kalimat terakhir tidak berubah |
| S16, sel Terjaga, `reason` `on` | "Stays awake, lid closed too" · "by Sidekick" / "Tetap bangun, juga lid tertutup" · "oleh Sidekick" | nilai tetap; keterangan "by Sidekick, plugged in" / "oleh Sidekick, dicolok" |
| S16, sel Terjaga, `reason` `job` | (tidak ada) | nilai tetap; keterangan "by Sidekick, job running on battery" / "oleh Sidekick, ada job di baterai" |
| S16, sel Terjaga, `reason` `on-battery` | (tidak ada) | "Sleeps as usual" / "Tidur seperti biasa"; keterangan "on battery, no job" / "pakai baterai, tanpa job" |
| S16, sel Terjaga, hanya `worker.keepAwake` (tanpa aturan R91), di baterai dengan job | "Sleeps when the lid closes" · "on battery" / "Tidur bila lid ditutup" · "pakai baterai" | "Awake while the job runs" / "Bangun selama ada job"; keterangan "on battery; a closed lid may still sleep it" / "pakai baterai; lid tertutup mungkin tetap menidurkannya". Berstatus dugaan sampai TRD T-43. K33: T-43 baru dijalankan sebagian (05-12) dan keadaan ini belum terukur, jadi tetap dugaan; yang terukur baris di bawah, di baterai tanpa job: tidur (TRD §18.6) |
| S16, sel Terjaga, hanya `worker.keepAwake`, dicolok atau di baterai tanpa job | "Stays awake on power" / "Tetap bangun saat dicolok"; "Sleeps when the lid closes" · "on battery" | tidak berubah |
| S16, worker `off` yang pembacaan terakhirnya `on-battery` | sel Terjaga berisi nilai terakhir | sama; dengan PRD Q59: kartu menambah kemungkinan tidur. K32: Q59 dijawab dengan usulnya; teksnya di baris K32 di bawah |
| S15, kalimat kepala Kuota (R120) | "left of each provider window · flagged below 10%" / "sisa jatah tiap jendela provider · ditandai di bawah 10%" (dengan `quota.lowPct` 0 bagian kedua menjadi "flags off" / "tanda mati") | EN: "Left of each provider window. Above 70% green, 30 to 70% yellow, below 30% red. Warning icon below 10%." ID: "Sisa jatah tiap jendela provider. Di atas 70% hijau, 30 sampai 70% kuning, di bawah 30% merah. Ikon peringatan di bawah 10%." Angka 10 = `quota.lowPct`. Dengan `quota.lowPct` 0 kalimat terakhir menjadi "No warning icon: the threshold is off." / "Tanpa ikon peringatan: ambangnya mati." |
| Terminal, `run` lewat vpn dengan folder besar | (tidak ada; kiriman berjalan tanpa pesan) | satu baris, BSD §11.4 (CLI berbahasa Inggris) |
| `ssh-test` dan `doctor`, nama tidak ter-resolve | "(user) add Host <alias> to ~/.ssh/config", juga saat Host ada | Host ada: nama tujuan tidak ter-resolve dari jaringan ini, pakai jalur vpn; kata di BSD §11.6. Host tidak ada: seperti sekarang |
| K32 (Q59). S16, baris masalah worker tak terjangkau yang `sleepReason` terakhirnya `on-battery` | "Not reachable since <jam>" · "New jobs go to the other workers." / "Tak terjangkau sejak <jam>" · "Job baru dikirim ke worker lain." | judul tetap; petunjuknya didahului "Last seen on battery with no job, so it may be asleep." / "Terakhir terlihat pakai baterai tanpa job, mungkin sedang tidur." Sel Terjaga tetap berisi nilai terakhir. Ringkasan (S1, S3) tidak berubah (bacaan penyusun atas kata kartu) |
| K32 (Q59). Telegram, worker tak terjangkau, keadaan yang sama | satu baris: "<nama> is unreachable since <jam>" / "<nama> tidak terjangkau sejak <jam>" | baris itu tetap; baris kedua berisi kalimat yang sama (BSD §11.3) |
| K32 (Q63). S2 dan S3, baris SSD bersama, worker berjalur `vpn` yang share-nya tidak ter-mount | "Disconnected on <worker> <jam>" / "Terputus di <worker> <jam>", berwarna `fail`; dengan satu worker nama worker tidak ditulis | "Not mounted on <worker> (vpn path)" / "Tidak di-mount di <worker> (jalur vpn)", berwarna `text2`, tanpa jam; dengan satu worker "Not mounted (vpn path)" / "Tidak di-mount (jalur vpn)". Hanya kalau tidak ada worker di `cable` atau `lan` yang share-nya putus; kalau ada, baris itu seperti sekarang untuk worker tersebut. Masalah "Shared SSD disconnected" di Ringkasan dan tombol Reconnect SSD tidak dibuat untuk worker berjalur `vpn` |
| K32 (Q62). Terminal, kiriman lewat vpn melewati 120 dtk | (tidak ada; kiriman berjalan sampai selesai) | satu baris, BSD §11.4 |

Temuan desainer yang masuk 1.3.5 (R121); kata dan nilainya di DBD §19, ringkasnya: S9 web melipat sumber hanya
kalau semua jendelanya 30 ke atas, dengan kalimat "…: all above 30%." / "…: semua di atas 30%." (B-5); S20 tanpa
Periksa sekarang saat versi baru sudah ditemukan (B-6); perintah `sidekick update` di S6 dan S20 worker tertulis
sebagai kode (B-7); pita perangkat di S9 web tidak sejajar tepi isi (B-8; review tidak memberi nilai
perbaikannya, DBD D-39); di S20 tidak bisa mengganti app, Unduh menjadi tombol utama (B-9); di S16 baris
pembaruan tertunda berwarna `text2` dan tidak dihitung, yang gagal `fail` dan dihitung (B-10).

Kondisi tambahan:
| Kondisi | Tampilan | Pemulihan |
|---|---|---|
| Worker di baterai, tanpa job | S16: Tidur seperti biasa, pakai baterai, tanpa job; tanpa tanda peringatan dan tanpa pesan | (tidak perlu); colok charger untuk tetap bangun |
| Worker di baterai, ada job | S16: tetap bangun, oleh Sidekick, ada job di baterai | otomatis saat job selesai |
| Worker tidur di baterai lalu tak terjangkau | S1 dan S16 seperti worker tak terjangkau; satu pesan (R25); tambahan teks menurut PRD Q59 (K32: berlaku; hanya kalau host sempat membaca kesehatan worker sesudah charger dicabut, TRD §18.6) | buka lid atau colok; job baru ke worker lain atau host |
| Job tiba sesaat sebelum lid ditutup di baterai | job terputus (`interrupted`) kalau lid ditutup sebelum siklus berikut di worker | ulangi job; batasan TRD §18.6 |
| Folder terlalu besar untuk vpn | Terminal: satu baris dengan ukuran dan ambang; job jalan di host; Riwayat bertanda fallback | naikkan `run.vpnMaxMB`, kecilkan kiriman lewat `syncExclude`, atau tunggu worker kembali ke LAN |
| Ukuran kiriman tidak terbaca | Terminal: satu baris; job jalan di host | periksa folder dan `syncExclude` |
| Disk worker hampir penuh (U148), dan tidak ada worker lain atau yang lain sibuk tanpa antrean | Terminal: satu baris dengan sisa disk dan ambang; job tidak jalan di mana pun; Riwayat "Ditolak · disk worker hampir penuh" | kosongkan disk worker (`sidekick clean run <worker>`), atau ubah `run.minDiskGB` |
| Run terputus selagi job jalan, worker terjangkau | hasil sebagian kembali ke host (PRD Q65); tidak ada folder tertinggal (K32, Q61: nama di `syncExclude` boleh tersisa); Riwayat `interrupted` | ulangi job |
| Kirim gagal, worker tak terjangkau | folder dihapus pada kontak berikut, tanpa pesan; job jalan di host | otomatis |
| Hasil belum tertarik | seperti sekarang: pesan menyebut letak folder di worker | tarik dengan tangan; run berikut dari folder yang sama di slot itu menimpanya |
| Share tidak ter-mount, worker di jalur vpn | `doctor`: peringatan, bukan gagal; perbaikan beralamat Tailscale | mount saat kembali ke LAN, atau jalankan perbaikannya |
| Satu kegagalan sesaat di jalur vpn | tidak tampil; perintah lanjut | otomatis (A54) |
| K32 (Q64). Folder terlalu besar untuk vpn, ada worker lain di `cable` atau `lan` | tanpa pesan; job jalan di worker itu, menunggu slotnya kalau penuh (R85) | (tidak perlu) |
| K32 (Q62). Kiriman lewat vpn belum selesai dalam 120 dtk | Terminal: satu baris; job jalan di host; Riwayat bertanda fallback; tidak ada kiriman tertinggal di worker | tunggu worker kembali ke LAN, atau kecilkan kiriman lewat `syncExclude`. Batas 120 dtk belum bisa diubah (PRD Q66) |
| K32 (Q63). Share tidak ter-mount, worker di jalur vpn | S2 dan S3: baris SSD bersama menulis tidak di-mount di jalur vpn; tanpa masalah di Ringkasan dan tanpa pesan | mount saat kembali ke LAN |
| K33 (R122). Job terakhir selesai di baterai dengan lid tertutup | hasil job kembali ke host; dalam satu siklus worker tidur, lalu S1 dan S16 seperti worker tak terjangkau; satu pesan (R25), dengan keterangan kemungkinan tidur hanya kalau pembacaan kesehatan terakhir sudah melihat `on-battery` (TRD §18.6). Tanpa teks baru | buka lid atau colok; job baru ke worker lain atau host |
| K33. Worker 1.3.5, keadaan yang sama | `disablesleep` 0 dan `reason` `on-battery`, jadi sel Terjaga menulis Tidur seperti biasa (menurut alasan itu; kartunya tidak dicatat uji), tetapi worker tetap bangun dan terjangkau (teramati 05-12) | perbarui worker ke 1.3.6; sementara itu buka lalu tutup lid (tidak diuji), atau colok supaya baterai tidak terkuras |
| K34 (R122). `disablesleep` dilepas di baterai dengan lid tertutup karena sebab lain: charger dicabut, baterai rendah, host tidak terdengar 10 menit, saklar dimatikan, app worker ditutup | pada siklus pelepasan itu worker tidur. Charger dicabut, baterai rendah, app ditutup: S1 dan S16 seperti worker tak terjangkau dan satu pesan (R25). Host tidak terdengar: tanpa pesan tambahan (worker itu sudah tak terjangkau, atau host tidak jalan). Saklar dimatikan: worker tampil mati seperti biasa, tanpa pesan. Baterai rendah: pesan baterai (A42) lebih dulu, kalau host sempat membacanya dalam satu siklus itu. Job yang masih jalan di worker itu terputus (TRD §15.6). Tanpa teks baru. Bacaan kode, tidak dijalankan | buka lid atau colok; job baru ke worker lain atau host |

## 24. Layar tambahan v1.4 (PRD §43, K35)
Lingkup disetujui pemilik (K35); Q68–Q73 dijawab pemilik 07-12 lewat K36 (C2 mati bawaan, pola render saja,
slot penuh antre, ambang C3 1 inti/5 menit, isi papan worker, tanpa sasaran angka). Isi, alur, dan kata di §24
sampai §26 usul penyusun, belum ditinjau. Rupa dan kata final: DBD D-40 sampai D-43.
| ID | Layar | Isi | Kebutuhan |
|---|---|---|---|
| S21 | Blok Mesin (bagian S8 di app host dan worker; perluasan bagian Mesin S9) | Host lalu tiap worker: nama dan jenis, keadaan, beban, CPU, RAM bebas, slot n dari maks dan menunggu, job berjalan dengan label dan lama. Di host: tanda kerja berat di luar Sidekick. Web host dengan sesi: saklar per worker (K37, DBD D-44); melepas lewat dialog "Lepas <nama>?", mengambil langsung; gagal = banner "Saklar <nama> belum berubah", 401 = layar masuk | U110, U111, U112, U123, U125 |
| S23 | Lembar "Buka di HP" dari Pengaturan > Papan dan halaman web (host; K38, DBD D-45) | Baris Halaman HP (keadaan + tombol). Lembar dibaca saat dibuka dan tiap Periksa lagi lewat `web url --json` dengan config draf: tanpa Tailscale → peringatan + Periksa lagi; serve belum aktif → perintah + Salin perintah + Periksa lagi; laporan latar mati → Pasang laporan latar; siap → QR + langkah (langkah 3 login, atau catatan hanya-baca) + alamat + Salin alamat + Selesai. Esc/Tutup menutup | U126 |
| S22 | Papan di app worker (dan halaman web worker bila `web.port` diisi) | S8 dengan S21 dan S18, hanya-baca: tanpa tombol aksi, tanpa saklar, kartu tidak membuka harness; satu kalimat bahwa aksi dilakukan di host; jam data. Halaman web worker menyajikan salinan yang sama | U113, U114, U115 |

S8 berubah: S21 selalu tampil, juga saat semua kolom kosong; letak di atas empat kolom hanya USUL, menunggu
D-40. Urutan visual/fokus final tetap desainer. Empat kolom dan kartunya tidak berubah. S9: bagian Mesin yang
ada mendapat angka, job, dan tanda S21. App worker menambah butir Papan di sidebar;
kalau `web.port` diisi di worker, halaman web worker menyajikan S22 yang sama dari salinan papan host.
Kalimat §15 bahwa app worker tidak menampilkan S18 tidak berlaku lagi (K35). Kuota, kesehatan, dan statistik
tetap seperti §15. C2 tidak punya layar: perintah `sidekick auto` dan Riwayat.

## 25. Alur tambahan v1.4
**A55 Lihat mesin (U110–U112).** `watch` tiap siklus → `status --json` → keadaan mesin berubah atau 60 dtk lewat →
`board.json` ditulis dengan `machines[]` → app host dan web membaca seperti A6 → S21. Worker dinyalakan → paling
lama anggaran bersyarat TRD U112 kemudian barisnya menulis menyala, jalur, dan 0 dari n. T-49/T-50 mengukur
siklus nyata, adaptor, publikasi dan refresh; bukan janji tetap 120/210 dtk. Job mulai → label tampil di mesin
itu dan kartu Sedang kerja. Angka >3 menit memakai umur `machinesAt`, bukan waktu refresh UI.

**A56 Papan di worker (U113–U115).** Host menulis `board.json` → salinan tersaring → siklus status berikut: dikirim
ke worker lewat ssh yang sama → app worker membaca `~/.sidekick/board.json` tiap 60 dtk selama halaman Papan
terbuka; halaman web worker (bila `web.port` diisi) menyajikan salinan yang sama → S22. Klik kartu: tidak ada yang
terjadi. Pemilik mau menjawab → membuka app host atau halaman web host (A17). `board.toWorkers:false` → cache
dicabut di worker terjangkau pada kontak ssh berikut, termasuk 1.3.x; S22/web 1.4 mengosongkan pada refresh
berikut. Worker offline menunggu kontak. Kartu terpotong → tanda `truncated`, bukan mengklaim papan lengkap.

**A57 Job otomatis (U118, U119, U120, U121).** Sekali: `sidekick auto on` di host → folder shim ditaruh di depan PATH agen.
Lalu (pola `npm test` sudah diaktifkan eksplisit di `auto.projects` proyek itu; bawaan hanya render): agen
menjalankan `npm test` → shim → tidak ada pengecualian dan argv cocok pola proyek →
`sidekick run --auto` → A3 (pilih worker, kirim, jalan, tarik) → kode keluar job dikembalikan ke agen → Riwayat
bertanda otomatis. Ada pengecualian atau di luar pola → program asli jalan di tempat, tanpa jejak di Sidekick.
Semua slot terisi → job antre seperti `run`; slot bebas → mulai; `queue.waitMinutes` habis → perintah keluar 4
tanpa dijalankan (event end `expired`, tanpa start). Semua worker mati/off → host, tercatat fallback;
gagal kirim/VPN saat worker hidup → exit 1, bukan host. Mematikan: `sidekick auto off` (job berjalan tetap jalan).

**A58 Tanda kerja berat (U122–U124).** `watch` → `ps` UID/PID/PPID/PGID/%CPU/nama → keluarkan PID job host dan
turunannya, UID lain, serta pengecualian → sampel berturut ≥ambang selama `heavy.minutes` → tanda nama/CPU/sejak
pada S21 host. Sampel rendah/gagal memutus hitungan; dua siklus rendah/hilang menghapus tanda dan menutup interval
pada sampel tinggi terakhir ke `heavy.jsonl`. Kelompok aktif juga ikut `stats`; tidak ada tombol atau sinyal.

**A59 Laporan kepatuhan (U116, U117).** Tiap minggu maintainer menjalankan `sidekick stats` → bagian mingguan
(jendela 7×24 jam, `since`/`until`): process-seconds job lewat Sidekick, process-seconds kerja berat host yang
terdeteksi C3; interval dipangkas, hanya overlap beridentitas job host dibuang (TRD U117), persen bila penyebut
tidak nol → dicatat di luar repo. Angka job/group-seconds bukan CPU-seconds/wall-clock atau kepatuhan lengkap.

Teks baru (isi dan kata kerja penyusun, EN lalu ID; kata final DBD D-42):
| Tempat | Teks |
|---|---|
| S21, judul | "Machines" / "Mesin" (sudah ada di web) |
| S21, mesin menganggur | "idle" / "menganggur" (sudah ada di web) |
| S21, angka | "load <n> · CPU <n>% · <n>% memory free" / "beban <n> · CPU <n>% · RAM bebas <n>%" |
| S21, tanda host | "<program> at <n>% CPU since <jam>, not through Sidekick" / "<program> memakai CPU <n>% sejak <jam>, tidak lewat Sidekick" |
| S21, data tua | "Machine data from <jam>" / "Data mesin pukul <jam>" |
| S22, kalimat kepala | "Read only on this Mac. Answer and switch from the host." / "Hanya-baca di Mac ini. Jawab dan saklar dari host." |
| S22, data tua | "Board from the host at <jam>" / "Papan dari host pukul <jam>" |
| S22, kosong | "No board from the host yet. It arrives once the host reaches this Mac." / "Belum ada papan dari host. Datang begitu host menjangkau Mac ini." |
| S4 Riwayat, job otomatis | tanda "auto" / "otomatis" di baris job |
| Terminal, `auto on` | satu baris berisi folder shim dan cara menaruhnya di PATH (BSD §12.5) |

## 26. Kondisi tambahan v1.4
| Kondisi | Tampilan | Pemulihan |
|---|---|---|
| Memuat (siklus pertama) | S21 dengan nama mesin dari config dan angka kosong; S22 seperti kondisi Memeriksa §4 | otomatis |
| Semua mesin menganggur, kolom kosong | S21 penuh; tiap kolom menulis teks kosongnya seperti sekarang | (tidak perlu) |
| Worker dimatikan, tak terjangkau, atau terkunci | tetap di S21 dengan keadaannya dan tanpa angka | seperti §4 dan §17 |
| Angka mesin lebih tua dari 3 menit | S21 menulis jam datanya; kartu tetap tampil | `watch` dijalankan lagi |
| `watch` tidak jalan | app host: S21 dari `board --json`, tanpa tanda kerja berat; kondisi §8 tetap | tombol pasang `watch` |
| Host tak terjangkau dari worker | S22 menampilkan papan terakhir dengan jamnya | otomatis saat host kembali |
| Belum ada kiriman atau cache sudah dicabut | S22 kosong dengan sebab yang diketahui; jangan menebak versi host dari berkas yang tidak ada | perbarui host, atau nyalakan kuncinya |
| Host 1.3.x/downgrade atau worker offline saat pencabutan | cache lama bisa tetap tampil dengan jamnya; `board.toWorkers:false` mencabut worker 1.3.x/1.4 saat kontak kembali, web/UI 1.4 kosong pada refresh berikut | bersihkan cache saat downgrade; tunggu kontak bila offline |
| Berkas papan di worker rusak | sama dengan belum ada | otomatis pada kiriman berikut |
| Worker 1.3.x dengan host 1.4 | app worker tanpa halaman Papan, seperti sekarang | selaraskan worker (R99) |
| Akses ditolak: aksi papan dari worker | CLI keluar 2 dengan pesan hanya di host; app tidak punya tombolnya | lakukan di host atau web |
| C2 mati (bawaan) | perintah tanpa awalan jalan di tempat | `sidekick auto on` |
| C2: folder di luar `dataRoot`, perintah interaktif, folder bertanda lokal, di luar pola | jalan di tempat, tanpa pesan | pindahkan proyek, atau pakai `sidekick run` |
| C2: semua slot worker terisi | perintah ANTRE seperti `run`; sesudah slot bebas ia mulai; `queue.waitMinutes` habis → keluar 4 dengan `sidekick: queue expired`, perintah tidak dijalankan; `queue.waitMinutes` 0 → langsung 4 (`sidekick: queue disabled`), tidak pindah ke host | tunggu, atau jalankan `sidekick run` sendiri dengan `--on` |
| C2: semua worker mati | jalan di host; satu baris stderr `no worker available` seperti `run`; Riwayat bertanda fallback dan otomatis | nyalakan worker |
| C2: kirim gagal atau batas VPN dengan worker masih hidup | exit 1 dengan sebab, program tidak mulai dan tidak jatuh ke host | perbaiki kiriman, atau pilih `sidekick run` manual |
| C2: hasil tidak tertarik | pesan letak hasil di worker (kondisi §23) | tarik dengan tangan |
| C2: perintah butuh layanan atau lingkungan host | job gagal di worker; Riwayat gagal | `.sidekick-local` di folder itu, atau keluarkan polanya |
| C3 mati (`heavy.minutes` 0) | tidak ada tanda | setel kuncinya |
| C3: proses berat selesai | tanda hilang paling lama dua siklus kemudian | (tidak perlu) |
| C3: program yang memang selalu sibuk | ditandai terus | tambahkan ke `heavy.exclude` |

## 27. S24: Peringatan sesi Hermes panjang di papan host (v1.4)
Alur U128: snapshot host (BSD §12.7) → Papan app S8 atau web host dengan login S9 → satu baris per sesi layak.
App memakai `board.json` atau `board --json` melalui pemuatan papan yang ada; web memakai rute papan yang sudah
ada. Gunakan area catatan papan (DBD D-46). Tidak ada peran, halaman, kartu, perubahan hitungan, atau notifikasi baru.

| Keadaan | Tampilan dan langkah pengguna |
|---|---|
| Snapshot belum tersedia | Papan mempertahankan keadaan muat/gagal yang ada. Bagian sesi tidak punya pemuat terpisah. |
| Ada sesi layak | `Sesi Hermes panjang` / `Long Hermes sessions`; satu baris misalnya `default · Sesi uji · 301 pesan` (sintetis). Jika nama tidak ada, tampilkan profil dan jumlah saja. |
| Ada tautan Telegram asli dan valid | Kontrol `Telegram` membuka tujuan itu. Tanpa bukti, atau jika tautan tidak lolos validasi, tampilkan teks saja. Tidak ada aksi `/new`, hapus, atau pemadatan. |
| Hermes tidak ada, atau tidak ada hasil | Sembunyikan seluruh bagian, tanpa peringatan tambahan. Papan lain tetap tersedia. |
| Satu DB hilang, terkunci, rusak, atau skemanya tak cocok | Lewati sumber itu. Hasil profil sehat tetap tampil; tiap pemuatan papan berikutnya memakai hasil baca terbaru. |
| Worker atau web tanpa login | Bagian tidak ditampilkan; salinan dan payload tidak membawa daftar atau metadata baru fitur ini. |
| Ruang sempit | Pakai pola teks ringkas papan; jangan korbankan label/jumlah atau akses keyboard ke tautan asli. Detail dan gerbang desain: D-46. |

Rujukan: PRD K40/U128/AC109, TRD §19.9/T-56, BSD §12.7, IPD T105. Alur ini diimplementasikan 09-12 (t_c84abc82);
T-56 dijalankan `cli/tests/v14.sh`. Uji dua Mac dan review desain Leo belum.

## 28. S25: Kembali ke versi lama, item login, ikon Dock (v1.4)

Alur U129: Pengaturan (S6 pada host) → tombol `Back to the old version…` hanya bila `<bundle>.old` ada → dialog
`Go back to the old Sidekick?` → `Go back` → app menjalankan `sidekick update back`, menampilkan tahap `Going back…`
dari log yang sama seperti pasang, lalu keadaan akhir (berhasil atau galat) di baris yang sudah ada.
Alur U130: Pengaturan → saklar `Open Sidekick at login` → item login macOS, atau agen login bila macOS menolak.
Alur U131: peluncuran app (Dock, Cmd-Tab, menu bar) → tanpa jendela; klik ikon Dock saat tidak ada jendela → Ringkasan.

| Keadaan | Tampilan dan langkah pengguna |
|---|---|
| `.old` tidak ada (belum pernah memasang versi baru) | Tombol undo tidak tampil. Tidak ada keterangan tambahan; pasang versi baru dulu. |
| Undo berjalan | Tahap `Going back…` dengan pola tahap pasang yang ada; batal = hentikan proses (perintah tidak punya tahap batal, jadi tidak ada tombol batal baru). |
| Undo berhasil | Baris hasil menyebut versi lama yang sekarang dipakai dan bahwa app yang lebih baru dihapus. App ditutup lalu dibuka lagi versi lama. |
| Undo gagal: tidak ada app lama | Baris galat dari perintah (keluar 4); app sekarang tidak berubah. |
| Undo gagal: berkas tidak terbaca atau pemindahan gagal | Baris galat; app yang sekarang tetap atau dikembalikan. |
| Item login diterima macOS | Saklar menyala; baris bantuan kosong. |
| Item login ditolak (build ad-hoc) | Saklar menyala lewat agen login; satu baris: `macOS refused the login item, so Sidekick registered a login agent instead.` |
| macOS menunggu persetujuan dan belum ada agen | Baris bantuan menyebut System Settings > General > Login Items. |
| App dibuka dari Dock saat ada jendela | Tidak ada perubahan fokus jendela; jendela yang ada tetap di depan. |
| App dibuka dari Dock saat tidak ada jendela | Ringkasan tampil. |
| Ruang sempit atau pembaca layar | Tombol dan saklar memakai pola kontrol yang ada dengan label utuh; tidak ada tombol ikon-saja baru. Detail: D-47, D-48. |

Rujukan: PRD U129–U131/AC110–AC112, TRD §19.10, BSD §12.8/§12.9, IPD T106. Diimplementasikan 10-12; U129 punya
dua butir tes di `cli/tests/cli.sh`, U130/U131 hanya bukti build dan pengukuran manual.

## 29. S26: Papan lebar di web dan Segarkan app (v1.4)

Alur U132: papan web dibuka dari HP, iPad, atau desktop → lebar layar menentukan tata letak → HP memakai tab,
iPad/desktop memakai empat kolom sejajar. Alur U133: tombol Segarkan di toolbar jendela app (semua halaman) atau
⌘R → status, papan, kuota, dan pembaruan dibaca ulang → tampilan berganti tanpa dialog.

| Keadaan | Tampilan dan langkah pengguna |
|---|---|
| HP (lebar <1000 px) | Bar tab empat segmen seperti sekarang; satu kolom terlihat; tab bisa dipilih dengan jari dan papan ketik. |
| iPad lanskap atau desktop (≥1000 px) | Empat kolom sejajar, tanpa bar tab; semua kartu terlihat sekaligus; tidak ada saklar mode. |
| Layar diputar atau jendela diubah | Tata letak berganti sendiri tanpa memuat ulang halaman; posisi gulir dan saringan yang ada dipertahankan. |
| Halaman tanpa login atau salinan worker | Tata letak sama; hanya aksi (jawab, saklar, tutup) yang tetap tidak ada. |
| Segarkan ditekan saat papan belum berubah | Papan dibaca ulang dari CLI; bila hasilnya sama, tampilan tidak berkedip dan tidak ada dialog "sudah diperbarui". |
| Segarkan ditekan saat CLI gagal | Baris galat papan yang ada dipakai; tidak ada jendela baru. |
| Halaman Papan atau Kuota | Tidak ada tombol Segarkan kedua; satu tombol di toolbar jendela melakukan papan dan kuota sekaligus. |
| Halaman Alat | `Compare again` duduk di baris judul halaman; toolbar hanya punya Segarkan. |
| Segarkan sedang bekerja | Tombol berganti roda berputar di tempatnya; klik berikutnya diabaikan; isi tidak berkedip. |
| Segarkan selesai | Satu baris `Dicek 19:04` muncul di atas isi ±2,5 dtk lalu hilang; pembaca layar mengumumkannya sekali. |

Rujukan: PRD U132/U133/AC113–AC114, TRD §19.11/T-58, BSD §12.10, DBD D-49, IPD T107.

## 30. S27: Sub-agent di kartu chat Hermes (v1.4.3, U141)
- Papan (app, web host, salinan worker): kartu chat Hermes di Bekerja, baris 3 = `sejak HH:MM · N sub-agent`.
- Induk diam (menunggu `delegate_task`) tetapi sub-agent masih menulis: kartu tetap di Bekerja dengan jam mulai sesi.
- Sub-agent selesai: hitungan turun saat `ended_at` terisi, atau paling lambat 10 menit sesudah pesan terakhirnya,
  ditambah satu siklus `watch` (20 dtk). Hitungan 0 = bagian `· N sub-agent` hilang; kartu mengikuti aturan lama.
- Tidak ada aksi baru; klik kartu tetap seperti kartu chat biasa.
- 1.4.4: label yang sama di kartu tugas Kanban (sub-agent worker), kartu omp, dan kartu Orca yang menjalankan omp
  (tugas `task`). Kartu Orca/omp yang menunggu tugas lebih dari 2 jam tetap di Bekerja selama hitungannya ≥1.
