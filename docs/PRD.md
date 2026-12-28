# PRD — Sidekick

- Pemilik: pemilik proyek · Penyusun: maintainer
- Versi 1.3 · 2026-12-01 · Status: draft 1.3; lingkup v1.0 disetujui pemilik (K9); v1.1 disetujui lewat ringkasan (K15); v1.2 dirilis 01-12; bagian v1.3 (§30–§36): Q27, Q28, Q29, Q30, dan Q32 dijawab pemilik 01-12 (K20), Q43 dan Q44 pada hari yang sama (K21), rincian `claim` dan batasan job CI disetujui (K22), Q31, Q33–Q35, dan Q37–Q41 lewat K23, empat usulan dan dua pilihan desain lewat K24 (02-12), tidur worker lewat K25 (02-12, mengganti sebagian K23); Q45 dijawab pemilik 02-12 (K26); cara rilis v1.3 diputuskan pemilik 03-12 (K27: dirilis dengan tidur worker mati secara bawaan); Q36 dijawab desainer 02-12 kecuali D-36 (DBD §14), usulan yang tidak ditanyakan belum ditinjau pemilik; v1.3.0 dirilis 03-12, 1.3.1 pada 03-12, 1.3.2 pada 04-12 (susulan di §37); bagian v1.3.3 (§38): pembaruan app disetujui pemilik 04-12 (K28), Q46–Q55 dijawab pemilik 04-12 (K29), DBD D-37 dijawab sebagian oleh desainer 04-12 (DBD §19); warna kuota (§39) disetujui pemilik 04-12 (K30), Q56 dan Q57 belum dijawab pemilik, DBD D-38 dijawab desainer 04-12; v1.3.3 dan 1.3.4 dirilis 04-12 (susulan di §40); bagian v1.3.5 (§41): dua usulan disetujui pemilik 04-12 (K31), butir lainnya usul penyusun, Q58 sampai Q65 dijawab maintainer atas izin umum pemilik (K32, 05-12), Q66 dan DBD D-39 terbuka, belum ada kode; sesudah itu, 05-12: v1.3.5 dibangun dan dirilis (tag pada `25fa62c`) dan diuji nyata pada hari yang sama; bagian v1.3.6 (§42): satu perbaikan tidur worker disetujui pemilik 05-12 (K33), Q67 dijawab pemilik 05-12 dan perbaikan itu diperluas ke setiap pelepasan di baterai dengan lid tertutup (K34), belum dirilis; sesudah itu, 05-12: v1.3.6 dirilis (tag pada `55525a4`); bagian v1.4 (§43): lingkup lima butir disetujui pemilik 07-12 (K35); Q68–Q73 dijawab pemilik pada 07-12 ±18:3x WITA (K36); rincian teknis tetap usul penyusun sampai ringkasan disetujui; DBD D-40–D-43 terbuka; belum ada kode
- Susulan 15-12: bagian v1.4.3 (§44): K41 disetujui pemilik 15-12 ("gas"); sub-agent Kanban TERBUKA. Bagian ini ditulis Claude Opus 5.5.
- Susulan 15-12: bagian v1.4.4 (§45): K42 disetujui pemilik 15-12 ("gas"), menutup sub-agent Kanban yang TERBUKA di §44. Ditulis Claude Opus 5.5.
- Disusun bersama agen LLM (Claude Fable 5.2); keputusan tetap dari pemilik.

## 1. Masalah
Satu Mac (host) memikul semua layanan 24 jam dan semua kerja berat, sementara Mac kedua di meja yang sama sering
menganggur. Skrip pengalihan kerja sudah ada dan jalan (kirim job, saklar worker, samakan alat), tapi statusnya tidak terlihat: pemilik harus bertanya ke bot untuk tahu apakah Mac kedua
menyala, lewat kabel atau WiFi, SSD tersambung, atau ada job yang sedang jalan.

Kata pemilik: "aku ingin ada UI yang bisa kelihatan dan ada status nya, jadi tau tanpa bertanya ke kamu".

Tujuan app menurut pemilik (27-11): "apps ini diciptakan untuk beban kerja macmini bisa terbagi dan tidak kerja
sendirian".

## 2. Pengguna
- **Pemilik dua Mac**: melihat status sekilas, menekan "keluar/balik" saat membawa laptop.
- **Agen/bot di host**: mengirim job lewat CLI, tidak memakai UI.
- **Pengguna GitHub**: orang lain dengan pasangan Mac serupa; memasang dari rilis, mengisi pengaturan sendiri.

## 3. Tujuan terukur
| ID | Tujuan | Ukuran |
|---|---|---|
| G1 | Status terlihat tanpa bertanya | Semua status di §4 R1–R6 tampil ≤30 dtk setelah berubah |
| G2 | Beban berat pindah dari host | Job lewat CLI jalan di worker saat on; render Hyperframes 46,7 dtk video: 20,7 dtk di worker vs 46,1 dtk di host (diukur 27-11) |
| G3 | Fallback tanpa campur tangan | Worker off/tak terjangkau → job jalan di host, 100% kasus uji |
| G4 | Bisa dipakai orang lain | Repo publik tanpa host, IP, akun, path, atau kunci milik pemilik |

## 4. Kebutuhan
| ID | Kebutuhan | Prioritas |
|---|---|---|
| R1 | Status saklar worker (on/off) dan alasan off (manual / tak terjangkau) | wajib |
| R2 | Jalur aktif ke worker: kabel Thunderbolt, LAN, atau VPN (Tailscale) | wajib |
| R3 | Status SSD bersama di worker (mount SMB) | wajib |
| R4 | Status port yang diteruskan ke worker (mis. proxy model 127.0.0.1:20128) | wajib |
| R5 | Beban CPU, RAM bebas, disk sisa worker | wajib |
| R6 | Daftar job berjalan: perintah, folder, lama jalan, mesin | wajib |
| R7 | Tombol: worker keluar / balik, sambung ulang SSD, mulai ulang tunnel | wajib |
| R8 | Riwayat job (≥ 200 terakhir): mulai, selesai, durasi, kode keluar, mesin, fallback ya/tidak | wajib |
| R9 | Notifikasi macOS: worker putus, SSD putus, tunnel mati, job gagal, job selesai > 60 dtk | wajib |
| R10 | Selisih alat host vs worker (brew/cask/npm -g/uv tool) + tombol "samakan" | wajib |
| R11 | CLI `sidekick run <perintah>` setara `kerja-di-macbook` (sinkron → jalan → tarik hasil → bersihkan) | wajib |
| R12 | Penjaga data: folder di luar akar yang diizinkan (SSD) ditolak, exit 3 | wajib |
| R13 | Pengaturan: host worker, alias kabel/LAN/VPN, akar data, port diteruskan, daftar kecuali alat | wajib |
| R14 | Cari ulang IP kabel Thunderbolt (link-local berubah tiap colok/restart) | sebaiknya |
| R15 | Mode worker: app yang sama di Mac kedua menampilkan status lokal + job yang diterima | sebaiknya |
| R16 | Ikon menu bar merah bila R3/R4 gagal; angka = jumlah job | wajib |
| R17 | Banyak worker: daftar worker (nama, jenis Mac, tag); R1–R7, R10, R14 berlaku per worker | wajib |
| R18 | Pilih worker: `--on <nama>` > tag cocok (`--tag`) > worker on & menganggur dengan beban terendah; semua off/sibuk → host | wajib |
| R19 | Satu job berat per worker sekaligus (kunci per worker di host) | wajib |

## 5. Lingkup
- **Masuk:** satu host + satu atau lebih worker (dirancang & diuji sampai 3), macOS 14+, Apple silicon; job sekali
  jalan yang aman diulang.
- **Di luar lingkup v0.1:** lebih dari satu host, antrean/penjadwal (semua worker sibuk/off → job jalan di host), pembagian 50:50, pemindahan job yang sedang
  jalan, Linux/Windows, menjalankan layanan 24 jam di worker, App Store.

## 6. Kriteria penerimaan
- AC1 (R1–R6, R16): mematikan Wi-Fi worker → ikon berubah ≤30 dtk; menyalakan lagi → pulih ≤60 dtk.
- AC2 (R11, G3): saklar off → `sidekick run hostname` mencetak nama host; on → nama worker.
- AC3 (R12): `sidekick run` dari `/tmp` → exit 3, tidak ada berkas terkirim.
- AC4 (R8): 3 job (sukses, gagal, fallback) muncul di riwayat dengan kode keluar benar.
- AC5 (R9): cabut kabel TB + matikan Wi-Fi worker → satu notifikasi, bukan berulang tiap 30 dtk.
- AC6 (G4): `tools/check-private.sh` exit 0: pohon kerja + seluruh riwayat (`git log -p --all`) bersih dari pola data
  rumah. Polanya dibaca dari berkas DI LUAR repo (`~/.config/sidekick-dev/private-patterns`, satu ERE per baris),
  karena daftar pola itu sendiri data rumah.
- AC7 (R17–R19): dua worker (MacBook + worker uji `localhost`) → dua job bersamaan jatuh ke worker berbeda, job
  ketiga jalan di host; `--on` dan `--tag` dihormati.

## 7. Keputusan pemilik (kutipan)
- Nama: Sidekick, proyek pribadi pemilik (27-11).
- "aku mau apps ini jadi apps yang jadi, dan aku bisa share di github".
- Pembagian beban: kerja berat ke worker selama on, host cadangan — "aku ikut saran mu … tapi nanti jika macbook
  mati bisa kembali ke stelan macmini saja".
- Data kerja di SSD: "data\" yang di oper ke macbook tetap ikuti aturan di mac mini, seperti file nya harus di simpan di ssd external".
- Model lewat host: semua panggilan model dari worker lewat proxy model lokal di host (port diteruskan, R4).
- Alat 1:1: "buat dong 1:1 tools kita di macbook dan mac mini".
- Desain dikerjakan desainer terpisah, bukan oleh penyusun kode.

## 8. Keputusan Q1–Q5 (dijawab pemilik 2026-11-27)
- Q1 Distribusi: "rilis tanpa tanda tangan" → ad-hoc signed, tanpa notarisasi; README menjelaskan "Open Anyway".
- Q2 Lisensi: "gas lisensi MIT".
- Q3 Repo: akun GitHub `air-buddy410` ("benar di repo itu").
- Q4 Bahasa UI: "ya inggris dan indonesia".
- Q5 Multi-worker: "untuk case kita memang 1 host tapi ini kan mau aku share free di github, adakan fitur multi
  workernya" → v1 = 1 host + banyak worker (R17–R19).

## 9. Pertanyaan terbuka
- Q6 (dibuka 27-11, pemilik): "apps ini bisa di install dengan LLM lain? misal user lain mau pasang ini lewat claude bisa?
  atau ada server MCP biar bisa LLM lain juga setup langsung". Usulan maintainer: (a) `INSTALL-AGENT.md` + `sidekick doctor`
  supaya agen apa pun (Claude Code, Codex, Gemini CLI) bisa memasang dan memeriksa; langkah bersandi tetap diketik
  pengguna; (b) `sidekick mcp` (server MCP stdio: status, check, switch, run, tools) supaya LLM bisa memakai worker.
  **Keputusan pemilik 27-11: dua-duanya masuk v1** (+±5 jam).
- Tidak ada yang menahan T2. Persetujuan enam dokumen sebagai paket: menunggu pemilik.
- Desain v1 ditolak ("masih AI-SLOP bangetc"). v2: "aku suka logo A"; "warna aku suka tapi kurang dikit aja, coba
  biar bisa keliatan macbook dan macmini nya tersambung" → v3 oleh desainer.

## 10. Tujuan tambahan v1.0 (29-11)
| ID | Tujuan | Ukuran |
|---|---|---|
| G5 | Pekerjaan worker terlihat tanpa bertanya | job berjalan menampilkan label pengirim di menu Mac ≤30 dtk setelah mulai, dan di Telegram ≤30 dtk |
| G6 | Notifikasi lengkap | setiap job mulai dan selesai/gagal menurut aturan R25; ringkasan harian sekali sehari |
| G7 | Satu papan untuk semua harness | pemilik bisa menjawab empat pertanyaan §11 tanpa bertanya ke bot: worker sedang apa dan untuk siapa, job mana yang gagal, agen mana yang menunggu keputusannya, apa yang macet |

## 11. Empat pertanyaan pemilik (dasar kriteria papan)
Kata pemilik 29-11: "biar gampang aku track apa yang kelewat dan apa saja yang butuh keputusan dan mereka sedang apa".
Papan dianggap berguna kalau empat pertanyaan ini bisa dijawab tanpa bertanya ke bot: worker sedang mengerjakan apa
dan untuk siapa; job mana yang gagal; agen mana yang menunggu keputusan; apa yang macet atau terlewat.

## 12. Kebutuhan v1.0 (lanjutan §4)
| ID | Kebutuhan | Prioritas |
|---|---|---|
| R20 | Label pengirim per job (`--label` atau env), tampil di menu, Ringkasan, Riwayat, notifikasi, papan | wajib |
| R21 | Job luar (`claim`/`release`) untuk CI, memakai kunci worker yang sama | wajib |
| R22 | Lima baris terakhir log job berjalan di Ringkasan, diperbarui ≤2 dtk | wajib |
| R23 | Job yang sedang dijalankan worker tampil di app mode worker | wajib |
| R24 | `sidekick watch` di host bekerja tanpa app terbuka | wajib |
| R25 | Telegram: job mulai, selesai, gagal, masalah worker/SSD/tunnel; job luar hanya kalau gagal | wajib |
| R26 | Ringkasan harian pukul `telegram.summaryTime` | wajib |
| R27 | Notifikasi macOS mengikuti aturan R25 | wajib |
| R28 | `sidekick tools` membandingkan versi, bukan hanya nama | wajib |
| R29 | Versi CLI agen ikut dibandingkan (`tools.versions`) | sebaiknya |
| R30 | Berkas config agen disalin host ke worker menurut daftar pilihan pengguna | wajib |
| R31 | Sinkron otomatis saat worker menganggur | sebaiknya |
| R32 | `board --json`: empat kolom, semua sumber, bentuk satu | wajib |
| R33 | Sembilan adaptor sumber untuk tujuh harness dan job Sidekick sendiri; satu sumber gagal tidak menghilangkan yang lain | wajib |
| R34 | Tab Papan di app Mac | wajib |
| R35 | Papan hanya membaca; tidak ada tombol yang menjalankan atau menjawab | wajib |
| R36 | Panel pemakaian 9router hari ini per model dan provider | wajib |
| R37 | Halaman web papan untuk HP, hanya lewat Tailscale | wajib |

Rincian, urutan bangun, dan keputusan turunannya ada di `docs/SPEC-v1.md`; berkas itu dihapus setelah enam dokumen
ini menggantikannya.

## 13. Lingkup v1.0 (menggantikan §5)
- **Masuk:** R1–R37; tujuh harness (Hermes Agent lewat Kanban dan chat, Orca, omp, Claude Code, Codex, OpenCode,
  Antigravity) ditambah job Sidekick sendiri; macOS 15+ untuk fitur v1.0.
- **Di luar:** menjawab atau menjalankan apa pun dari papan dan Telegram; laporan mingguan; angka "waktu dihemat";
  notifikasi macOS di worker; log job di web atau Telegram; alat MCP untuk papan dan pemakaian; login web selain
  Tailscale; antrean job; adaptor untuk harness di luar tujuh itu; upgrade host otomatis.

## 14. Kriteria penerimaan v1.0
AC1–AC7 tetap. AC8–AC19 ada di `docs/SPEC-v1.md` §11 (label, claim, log langsung, Telegram, ringkasan, kesetaraan
alat, papan, keamanan, web, 9router, aksesibilitas, siklus `watch`).

## 15. Keputusan v1.0 (29-11)
- K9 "ikut saran semua" atas lima pertanyaan ringkasan: lingkup penuh dengan pemasangan bertahap di kedua Mac;
  "Kanban" dan path bawaan Hermes Agent boleh masuk repo; profil pribadi disembunyikan dari papan; pertanyaan chat
  tanpa tombol tidak masuk v1.0; 15 usulan penyusun diterima.
- Daftar lengkap dan butir yang masih terbuka: `docs/SPEC-v1.md` §14a.

## 16. v1.1 (30-11): bersih-bersih disk (`clean`)
Tanda di bagian v1.1 semua dokumen: Keputusan pemilik = kata pemilik, dikutip; Temuan penyusun = hasil ukur atau baca
kode; `[USUL]` = usulan penyusun, belum disetujui; TERBUKA = belum diputuskan, bawaan aman dipakai sementara.
`mole:` di rujukan kode = `/opt/homebrew/Cellar/mole/1.75.0/libexec/`.

### 16.1 Masalah
Kata pemilik 30-11: "bisa tidak ada fitur untuk clear cache bekas build, CI atau sampah yang menumpuk sehabis build aplikasi, deploy, merge, push untuk host dan sidekick? setiap agent bekerja pasti storage menurun. bisa kah buat fitur clean check dan bersihkan sampah otomatis? seperti apps MO ?"

Temuan penyusun (30-11, 16:45–18:48): sisa disk sistem host 49,3 GB, worker 32,1 GB, SSD kerja 205 GB (`df -k`,
GB desimal). `mo history --json` di host: 23 sesi `mo clean` antara 24-09 dan 30-11, median 3,85 GB per sesi; lima
sesi terakhir 56–255 dtk. Tidak ada penjadwal yang ditemukan di crontab atau LaunchAgents.

### 16.2 Tujuan terukur
| ID | Tujuan | Ukuran |
|---|---|---|
| G8 | Disk tidak habis tanpa campur tangan | sisa disk sistem di bawah ambang → kembali di atas ambang sesudah satu pembersihan otomatis, atau pemilik diberi tahu bahwa itu tidak cukup atau belum bisa jalan |
| G9 | Nol data non-ulang terhapus | tiap path yang dihapus otomatis adalah cache atau sisa build yang di-ignore git; log, Trash, dan path daftar lindung tidak pernah muncul sebagai REMOVED di catatan Mole |
| G10 | Keadaan disk terlihat tanpa bertanya | versi Mole, sisa disk, ukuran yang bisa dibersihkan, dan riwayat terakhir tampil per mesin di app dan di `clean check` |

## 17. Kebutuhan v1.1 (lanjutan §12)
| ID | Kebutuhan | Prioritas |
|---|---|---|
| R38 | `sidekick clean check [host\|<worker>] [--json]`: laporan baca-saja per mesin (versi Mole, sisa disk, ukuran golongan otomatis, ukuran golongan lapor, pembersihan terakhir) | wajib |
| R39 | `sidekick clean run [host\|<worker>]`: membersihkan golongan otomatis saja, tanpa tanya | wajib |
| R40 | Dua golongan (K11). Otomatis: cache dan sisa build/CI yang di-ignore git. Lapor: selain itu | wajib |
| R41 | Daftar lindung: Sidekick menulis whitelist Mole sebelum tiap `run`; entri milik pengguna tidak dihapus | wajib |
| R42 | Pemicu otomatis di `watch` (K12): sisa disk di bawah `clean.thresholdGB` dan mesin diam, paling sering sekali per `clean.minHours` | wajib |
| R43 | Tiap pembersihan tercatat di riwayat job; Telegram bila gagal atau membebaskan ≥ `clean.notifyGB` | wajib |
| R44 | Tampilan clean per mesin di app (K14), termasuk keadaan Mole belum terpasang dengan tombol pasang | wajib |
| R45 | `doctor`: Mole terpasang di host dan tiap worker; tidak ada = FAIL dengan satu perbaikan (K14) | wajib |
| R46 | Mole masuk daftar alat: keluar dari `tools.exclude`, `tools sync` memasangnya di worker (K10, K14) | wajib |
| R47 | `[USUL]` U16: golongan lapor bisa dihapus tangan lewat `sidekick clean run --all <mesin>` dengan konfirmasi ketik | sebaiknya |
| R48 | Batas: tidak pernah sudo; milik CI hanya dilapor; folder backup tidak disentuh (K13) | wajib |

## 18. Lingkup v1.1
- Masuk: R38–R48 di host dan worker, dengan Mole 1.75.x.
- Di luar: backup mesin virtual di SSD kerja (K13, sesi backup terpisah); `mo optimize`, `uninstall`, `installer`,
  `slim`; pembersihan tingkat sistem yang butuh sudo; folder `_work` dan toolcache runner CI (pengawas CI sudah
  me-reset `_work` tiap job, Sidekick hanya melapor ukurannya); alat MCP untuk `clean`; tampilan clean di halaman web.
- TERBUKA, tidak masuk sampai dijawab: `node_modules`, venv, vendor ikut otomatis (Q7).

## 19. Kriteria penerimaan v1.1
- AC20 (R38): `clean check --json` dengan `mo` tiruan mengembalikan bentuk BSD §7.2; tidak ada berkas terhapus dan
  `mo` tiruan hanya menerima `--version`, `--dry-run`, dan `history`.
- AC21 (R39–R41, G9): sesudah `clean run` di mesin tiruan, cache dan `.next` yang di-ignore hilang; `node_modules`,
  folder build yang tidak di-ignore, Trash, dan `~/Library/Logs/Sidekick` utuh; baris whitelist milik pengguna utuh.
- AC22 (R41): `mo` dipanggil tanpa `--dry-run` hanya sesudah berkas whitelist memuat blok Sidekick; gagal menulis
  whitelist → exit 1 dan `mo` tidak dipanggil.
- AC23 (R42): sisa di bawah ambang dan mesin diam → satu pembersihan; siklus `watch` berikutnya dalam `minHours` → nol.
  Worker terkunci atau host punya job berjalan → nol.
- AC24 (R43): pembersihan sukses di bawah `notifyGB` = nol pesan Telegram; gagal = satu pesan; baris mulai dan selesai
  ada di `jobs.jsonl` dengan label `sidekick: clean`.
- AC25 (R45, R46): tanpa `mo` di worker tiruan, `doctor` exit 1 dengan perbaikan `sidekick tools sync <worker>`, dan
  `tools sync` mencatat `brew install mole`.
- AC26 (R44): tampilan clean bisa dipakai dengan keyboard saja, berlabel VoiceOver, kontras ≥ 4,5:1, semua keadaan
  AFD §11 punya tangkapan demo.
- AC27 (R48): `sudo` tidak pernah muncul di perintah yang dijalankan Sidekick untuk `clean` (cek di tes tiruan).

## 20. Keputusan pemilik v1.1 (30-11)
K10–K13 = teks pilihan yang diklik pemilik. K14 = pertanyaan pemilik dan jawaban yang ia terima.
- K10 Mesin: "Sidekick memanggil Mole (mo clean/purge), dipasang juga di MacBook".
- K11 Yang boleh otomatis: "Hanya yang bisa dibuat ulang (cache, sisa build/CI yang di-ignore git); sisanya lapor saja".
- K12 Pemicu: "Saat sisa disk di bawah ambang (misal 20 GB), dan hanya kalau mesin sedang diam".
- K13 Backup mesin virtual ikut dibersihkan atau tidak: "Tidak, itu urusan backup (sesi terpisah)".
- K14 Pemilik bertanya: "jadi nanti ada plugin mole terinstall kelihatan di sidekick kan?" Jawaban yang ia terima
  (ringkasan penyusun, bukan kata pemilik): Mole tetap app Homebrew terpisah; terlihat di daftar alat (`tools`,
  dikeluarkan dari `tools.exclude`, `tools sync` memasangnya bila hilang) dan di tampilan clean per mesin (versi Mole,
  sisa disk, ukuran yang bisa dibersihkan, riwayat terakhir); bila tidak terpasang tampil teks Mole belum terpasang
  dengan tombol pasang, dan `doctor` FAIL dengan perbaikan.

- K15 (30-11, setelah draft T22): pemilik menjawab "aku ikut saran" atas lima pertanyaan ringkasan: draft v1.1 jadi
  dasar dan bagian CLI (T23–T26) mulai dengan bawaan aman; log dan Trash dilindungi permanen di whitelist Mole (Q9 =
  U17); purge otomatis mati, artefak build hanya dilapor (U24); SSD kerja di bawah ambang hanya dilapor (Q13); Mole
  pasangan skrip di worker dipakai apa adanya, tanpa Homebrew (Q15). Q7 dan Q8 tetap memakai bawaan aman.
- Temuan penyusun "mo clean sungguhan 30-11 13:56" dijalankan pemilik sendiri (kata pemilik: "aku yang menjalankan mole tadi").

## 21. Temuan penyusun yang mengubah rancangan (rincian TRD §13.2)
- Tanpa daftar lindung, `mo clean` menghapus log Sidekick sendiri: catatan Mole untuk sesi 30-11 13:56 di host memuat
  190 path REMOVED di `~/Library/Logs`, termasuk `~/Library/Logs/Sidekick`, dan 58 isi Trash.
- Menulis berkas whitelist membuang perlindungan bawaan opsional Mole (Gradle, model lokal, dan lain-lain) kalau
  bawaannya tidak ikut disalin.
- Mole tidak memeriksa git-ignore dan tidak punya opsi memilih jenis target; batas K11 harus dibuat Sidekick.
- Mole 1.75.0 sudah ada di worker, dipasang dengan skrip pemasang ke `/usr/local/bin/mo`, bukan lewat Homebrew, dan
  di luar PATH yang dipakai Sidekick untuk worker (`cli/sidekick:13`). `mo history` di worker: 16 sesi `mo clean`,
  terakhir 30-11 14:02 (4,59 GB). Brief penyusunan menulis Mole belum ada di worker; itu keliru untuk pemasangan
  skrip dan benar untuk Homebrew.

## 22. Pertanyaan terbuka v1.1
| ID | Hal | Bawaan aman sampai dijawab | Pemutus |
|---|---|---|---|
| Q7 | `node_modules`, venv, vendor ikut dihapus otomatis? (ditanya 30-11, belum dijawab) | TIDAK, hanya dilapor | pemilik |
| Q8 | Ambang (ditanya 30-11, belum dijawab) | 20 GB sisa, host dan worker, bisa diubah di config | pemilik |
| Q9 | `[USUL]` U17: `~/Library/Logs` dan Trash masuk daftar lindung dan menetap di whitelist Mole. Akibatnya `mo clean` yang dijalankan tangan juga tidak lagi mengosongkan Trash dan tidak menghapus log | dilindungi | pemilik |
| Q10 | `[USUL]` U18: `brew cleanup` dan prune Docker lokal, yang ikut dijalankan `mo clean`, dibiarkan | dibiarkan; keduanya membuang unduhan dan cache build | pemilik |
| Q11 | `[USUL]` U19: arti diam untuk host = tidak ada job Sidekick berjalan dan beban 1 menit di bawah jumlah inti. Temuan: beban 1 menit host 14,5–23,6 pada 10 inti tanpa satu pun job Sidekick (30-11 15:57–16:54, sebagian dari dry-run penyusun sendiri); kalau beban seperti itu biasa, pembersihan otomatis host jarang jalan dengan batas ini | batas beban dipakai; kalau tertahan lebih dari `minHours`, pemilik diberi tahu | pemilik |
| Q12 | `[USUL]` U20: `minHours` 6, `notifyGB` 1 | dipakai | pemilik |
| Q13 | SSD kerja (`dataRoot`) di bawah ambang: ikut memicu atau hanya dilapor? | hanya dilapor | pemilik |
| Q14 | Arah visual tampilan clean (DBD §10) | batas teknis DBD §9 saja; app belum dibangun | desainer |
| Q15 | Worker punya Mole pasangan skrip. K10 dan K14 menyebut Homebrew: pasangan skrip dihapus, dibiarkan berdampingan, atau dipakai apa adanya? | tidak menghapus apa pun; Homebrew dipasang saat integrasi atas izin pemilik | pemilik |

Butir uji teknis (pemutus maintainer): T-12 sampai T-17 di TRD §13.3.

## 23. v1.2 (30-11): papan bisa ditindaklanjuti dan login web
Tanda seperti §16: Keputusan pemilik = kata pemilik, dikutip; Temuan penyusun = hasil ukur atau baca kode; `[USUL]` =
usulan penyusun, belum disetujui; TERBUKA = belum diputuskan, bawaan aman dipakai sementara. `hermes:` di rujukan kode
= sumber Hermes Agent v0.23.5 yang terpasang di host, folder `hermes_cli/`. Rujukan `path:baris` di bagian v1.2 semua
dokumen menunjuk commit `697628b`. v1.2 dibangun sesudah v1.1 selesai (IPD).

### 23.1 Masalah
Kata pemilik 30-11: "need your decision, working, done today, stuck or missed. jika working dan done aman tapi need your decision atau stuck gimana caranya kita berinteraksi ke bot nya biar dia lanjut?"

Temuan penyusun (`state/board.json` 30-11 20:52): 159 kartu, yaitu 14 `decide`, 2 `stuck`, 2 `working`, 141 `done`. Semua
`decide` dari `hermes-kanban` dengan alasan `needs_input`. Dari 15 kartu Hermes Kanban yang diblokir (14 `decide` dan 1
`stuck`): 13 lebih tua dari 7 hari, 12 dari 14 hari, 6 dari 30 hari, tertua 49 hari. Papan tidak punya jalan menjawab:
klik kartu di app menjalankan `hermes kanban show <id>` dengan keluaran dibuang (`app/Sources/Board.swift:62`, dibaca
dari kode), halaman web tidak punya aksi (`cli/web/index.html:212`), dan kartu hanya memuat judul tugas, bukan
pertanyaan bot (`cli/sidekick:821`).

### 23.2 Tujuan terukur
| ID | Tujuan | Ukuran |
|---|---|---|
| G11 | Keputusan dijawab dari papan | dari Kirim sampai jawaban tercatat sebagai komentar dan tugas keluar dari `blocked`: ≤10 dtk, tanpa terminal, dari app dan dari HP |
| G12 | Kartu basi habis diputuskan | kartu Hermes Kanban yang diblokir lebih lama dari `board.staleDays`: 13 pada 30-11 → 0 sesudah pemilik memutuskan tiap kartu; tiap keputusan punya satu baris di catatan aksi |
| G13 | Halaman web hanya untuk pemilik | dengan login menyala, tanpa sesi isi papan dan semua aksi menjawab 401; sandi Mac tidak tersimpan dan tidak tercatat di mana pun; tebakan sandi berhenti di batas R57 |

## 24. Kebutuhan v1.2 (lanjutan §17)
| ID | Kebutuhan | Prioritas |
|---|---|---|
| R49 | Teks pertanyaan bot tampil di kartu Hermes Kanban yang diblokir, di app dan web (`[USUL]` U32, field `ask`) | wajib |
| R50 | Jawab (K16 butir 1): pemilik mengetik jawaban di app atau web; Sidekick menjalankan `hermes kanban comment` lalu `hermes kanban unblock` untuk tugas itu | wajib |
| R51 | Hasil tiap aksi dilaporkan apa adanya: tugas lanjut (`ready`), menunggu tugas induk (`todo`), keadaan kartu sudah berubah, atau gagal di tengah (jawaban tercatat, blokir belum terbuka) | wajib |
| R52 | Buka di Telegram (K16 butir 2): tautan ke chat bot pemilik tugas dengan nomor tugas sudah terisi; Sidekick tidak menulis dan tidak mengirim apa pun; tanpa username bot tombol tidak tampil | wajib |
| R53 | Daftar kartu basi (K16 butir 3): kartu Hermes Kanban yang diblokir lebih lama dari `board.staleDays`, tertua dulu | wajib |
| R54 | Tiap kartu basi diputuskan satu per satu: Tutup (dengan konfirmasi) atau Lanjut; tidak ada aksi massal | wajib |
| R55 | Login web memakai akun dan sandi Mac host (K17), dicek dengan `dscl . -authonly`; Sidekick tidak membuat, menyimpan, atau mencatat sandi | wajib |
| R56 | Sesi: cookie sesudah login, habis sendiri sesudah diam `web.sessionMinutes` dan paling lama 12 jam (`[USUL]` U36), tombol Keluar | wajib |
| R57 | Batas percobaan: 5 login gagal dalam 15 menit → semua login ditolak tanpa memanggil `dscl` sampai gagal tertua berumur 15 menit, dan satu pesan Telegram (`[USUL]` U37) | wajib |
| R58 | Catatan aksi: login berhasil, gagal, ditolak, keluar, jawab, lanjut, tutup, masing-masing satu baris di `state/actions.jsonl`, tanpa sandi dan tanpa isi jawaban | wajib |
| R59 | Satu kontrak CLI untuk app dan web: `sidekick board answer\|resume\|close <id-kartu>` | wajib |
| R60 | Halaman web tetap hanya lewat tailnet dan HTTPS (`tailscale serve`), server tetap di 127.0.0.1; tiap POST dilindungi CSRF | wajib |
| R61 | Batas aksi: hanya kartu Hermes Kanban berstatus `blocked`; perintah `hermes` dijalankan sebagai argv tanpa shell dengan id tervalidasi; Sidekick tidak pernah membuka DB Kanban dalam mode tulis | wajib |
| R62 | Tanpa CLI `hermes`: papan dan login tetap jalan, tombol aksi tidak tampil, dan `doctor` FAIL dengan satu perbaikan kalau sumber Hermes Kanban ada di mesin itu | wajib |
| R63 | `[USUL]` U42: tugas yang dipindah Hermes ke `triage`, dan tugas `ready` yang blokirnya sudah dibuka tetapi 10 menit belum diambil bot, tampil di kolom Macet atau terlewat. Tanpa ini pertanyaan kedua bot sesudah dijawab tidak tampil di papan (§28) | wajib |

## 25. Lingkup v1.2
- Masuk: R49–R63 di host, untuk kartu Hermes Kanban yang berstatus `blocked`.
- Perubahan lingkup atas keputusan pemilik K16 dan K17 (temuan penyusun, bukan dicoret diam-diam): R35 (papan hanya
  membaca, tanpa tombol yang menjalankan atau menjawab) dan dua butir Di luar di §13 (menjawab atau menjalankan apa pun
  dari papan dan Telegram; login web selain Tailscale) tidak berlaku lagi untuk tiga aksi K16 dan login K17. Sisanya
  tetap: sumber selain Hermes Kanban hanya-baca, Telegram tidak menjawab dan tidak menjalankan apa pun, dan R37 (hanya
  lewat Tailscale) tetap berlaku. Login adalah lapis kedua di atas Tailscale, bukan penggantinya.
- Di luar: aksi untuk sumber lain (Orca, chat Hermes, transkrip, job Sidekick gagal) dan untuk kartu tanpa kabar;
  jawab atau tutup massal; membuat, menugaskan ulang, atau menyunting tugas; menjawab dari Telegram; akses dari luar
  tailnet (Funnel); akun atau sandi buatan Sidekick; faktor kedua; alat MCP untuk aksi papan; login di worker.
- TERBUKA, memakai bawaan aman sampai dijawab: Q16–Q26.

## 26. Kriteria penerimaan v1.2
Semua dengan `hermes` dan `dscl` tiruan (IPD), kecuali disebut lain.
- AC28 (R49): tugas `blocked` di fixture dengan alasan blokir → kartu `board --json` memuat `ask` = teks itu, tanpa
  karakter kendali, paling panjang 1000 karakter; kartu sumber lain tidak punya `ask`.
- AC29 (R50, R59, R61): `board answer` memanggil `hermes` tepat dua kali dan berurutan, `comment` lalu `unblock`, dengan
  argv BSD §8.5. Jawaban `"; rm -rf ~` dan `--force` tiba sebagai satu unsur argv dan tidak dijalankan.
- AC30 (R51): `unblock` tiruan keluar 1 → exit 1 dan keluaran menyebut komentar sudah tertulis. Tugas yang sudah tidak
  `blocked` sebelum aksi → exit 4 dan nol panggilan `hermes`.
- AC31 (R61): id di luar pola, id yang tidak ada di papan, dan kartu bukan Hermes Kanban → exit 2 atau 4, nol
  panggilan `hermes`. Tes jalan dengan HOME tiruan dan papan fixture; papan asli tidak tersentuh (IPD).
- AC32 (R52): kartu yang profilnya ada di `board.bots` punya `chat` = `https://t.me/<username>?text=…` ter-enkode;
  tanpa entri `chat` null. Membuka tautan tidak menjalankan proses dan tidak menulis berkas.
- AC33 (R53, R54): kartu berumur 1 dan 9 hari dengan `staleDays` 7 → hanya yang 9 hari `stale: true`. `board close`
  dengan alasan → `comment` lalu `archive`; tanpa alasan → `archive` saja; tugas yang punya anak menunggu → exit 4,
  nol panggilan `hermes` (U33).
- AC34 (R55): sandi benar → 204 dan cookie `Secure; HttpOnly; SameSite=Strict`; sandi salah → 401. Sandi uji tidak
  muncul di argv `dscl` tiruan, di log server, di `actions.jsonl`, atau di berkas mana pun di bawah folder state.
- AC35 (R55, R60): tanpa sesi `GET /board.json` dan tiap POST aksi → 401; dengan sesi tetapi tanpa token CSRF atau
  dengan Origin asing → 403; nama akun selain akun yang menjalankan Sidekick → 401 dan `dscl` tidak dipanggil (U43).
- AC36 (R56): sesi diam melewati `web.sessionMinutes` → 401; `POST /logout` mematikan cookie saat itu juga; server
  mulai ulang → semua sesi hilang.
- AC37 (R57): 5 gagal → percobaan ke-6 dijawab 429 dengan `Retry-After`, jumlah panggilan `dscl` tetap 5, satu pesan
  Telegram diantre; sandi benar selama masa tolak tetap 429.
- AC38 (R58): tiap aksi meninggalkan tepat satu baris `actions.jsonl` berisi waktu, jalur, pelaku, aksi, id, hasil;
  tidak ada baris yang memuat isi jawaban, sandi, atau nama akun yang diketik saat gagal.
- AC39 (R62): tanpa `hermes` dan dengan `kanban.db` di fixture, semua kartu punya `actions: []`, `board answer` exit 1,
  `doctor` exit 1 dengan satu perbaikan, dan isi papan lainnya sama.
- AC40 (R50–R56): form login, form jawab, dan semua tombol bisa dipakai dengan keyboard saja, berlabel untuk pembaca
  layar, kontras ≥ 4,5:1, hasil aksi diumumkan; teks yang sedang diketik tidak hilang saat papan menyegarkan diri.
- AC41 (`[USUL]` U35): tanpa `web.login`, halaman berperilaku seperti v1.0: tiap POST ditolak, `board.json` yang
  disajikan tanpa `ask`, `actions`, dan `chat`; AC16 tetap lulus. Dengan `web.login` menyala tetapi tanpa Ruby,
  halaman tidak disajikan sama sekali.
- AC42 (R63): tugas `triage` di fixture → kartu `stuck` dengan `reason` `triage`. Tugas `ready` yang blokirnya dibuka
  11 menit lalu → `stuck` dengan `reason` `waiting-bot`; yang dibuka 5 menit lalu, dan tugas `todo`, tidak tampil.

## 27. Keputusan pemilik v1.2 (30-11)
- K16 Pemilik ditawari tiga fitur dan menjawab: "aku mau 3 fitur itu di buat". Tiga fitur yang ditawarkan (teks
  penyusun, bukan kata pemilik):
  1. Tombol Jawab di kartu Hermes Kanban: pemilik mengetik jawaban di app atau di web HP, Sidekick menjalankan
     `hermes kanban comment <id> "<jawaban>"` lalu `hermes kanban unblock <id>`.
  2. Tombol Buka di Telegram: membuka chat bot pemilik tugas dengan pesan berisi nomor tugas yang sudah terisi. Papan
     tetap tidak menulis apa pun untuk aksi ini.
  3. Bersihkan kartu basi: daftar kartu Butuh keputusan/Macet yang lama untuk diputuskan pemilik, tutup atau lanjut.
- K17 Kata pemilik: "dan di web kita bisa buat login sesuai username mac dan password mac bukan password yang di buat lagi".
  Artinya login web memakai akun dan sandi Mac host, tanpa sandi baru.

## 28. Temuan penyusun yang mengubah rancangan (rincian TRD §14.2)
- Kartu tidak membawa pertanyaan bot, jadi Jawab tidak bisa dipakai tanpa field baru (R49).
- `hermes` tidak ada di PATH `watch`; tanpa pencarian sendiri, aksi dari web selalu gagal.
- Membuka blokir tidak selalu berarti bot lanjut: tugas dengan induk terbuka jatuh ke `todo`, dan tugas yang sudah
  dijawab hilang dari papan sampai bot mengambilnya (R51, R63).
- Kalau bot bertanya lagi sesudah dijawab, Hermes memindahkan tugas itu ke `triage`, bukan kembali ke `blocked`, dan
  papan sekarang tidak menampilkan `triage`. Dibaca dari kode Hermes, belum diuji (TRD §14.2 butir 4). Karena itu R63
  ditandai wajib walau masih usulan.
- `block` tidak menutup kartu yang sudah diblokir. Pilihan nyata untuk Tutup: `complete` atau `archive`, dan keduanya
  melepas tugas anak (Q16).
- Lanjut tanpa jawaban pada kartu `needs_input` membuat bot jalan lagi dengan pertanyaan yang belum terjawab, lalu
  blokir berikutnya masuk `triage` seperti butir di atas (Q26).
- Username bot Telegram tidak tersimpan di config Hermes; mengambilnya butuh token bot, yang tidak boleh dibaca
  Sidekick (Q20).
- Tebakan sandi lewat web dihitung terhadap akun Mac sungguhan, dan sandi itu membuka seluruh Mac. Rem dari macOS
  bergantung pada kebijakan tiap mesin, jadi batas R57 wajib ada di Sidekick sendiri.

## 29. Pertanyaan terbuka v1.2
| ID | Hal | Bawaan aman sampai dijawab | Pemutus |
|---|---|---|---|
| Q16 | Tutup = `complete`, `archive`, atau lain? Temuan: `block` pada kartu yang sudah diblokir ditolak atau hanya mengisi jenis blokirnya; `complete` menandai selesai dan tampil di Selesai hari ini; `archive` menyembunyikan dan tidak ditemukan perintah pembatalnya; keduanya melepas tugas anak | `[USUL]` U33: komentar alasan lalu `archive`; ditolak kalau ada tugas anak yang menunggu | pemilik |
| Q17 | Umur berapa hari sebuah kartu disebut basi? Data 30-11: 13 kartu > 7 hari, 12 > 14, 6 > 30 | `[USUL]` U34: 7 hari, bisa diubah di config | pemilik |
| Q18 | App Mac ikut meminta sandi sebelum Jawab atau Tutup? | `[USUL]` U44: tidak; app jalan sebagai akun Mac yang sudah masuk, sama seperti Terminal. Tutup tetap minta konfirmasi | pemilik |
| Q19 | Akun Mac mana saja yang boleh login di web? | `[USUL]` U43: hanya akun yang menjalankan Sidekick; nama lain ditolak tanpa memanggil `dscl` | pemilik |
| Q20 | Dari mana username bot Telegram tiap profil? | `[USUL]` U40: diisi tangan di `board.bots`; tanpa isian tombol tidak tampil | pemilik |
| Q21 | Login menyala sendiri untuk pemasangan baru? | `[USUL]` U35: mati; halaman tetap seperti v1.0, dinyalakan di mesin pemilik saat integrasi | pemilik |
| Q22 | Lama sesi dan batas percobaan. Akibat angka usulan: paling banyak 480 tebakan sandi per hari dari dalam tailnet, tanpa kunci yang menetap | `[USUL]` U36 dan U37: diam 30 menit, paling lama 12 jam; 5 gagal per 15 menit | pemilik |
| Q23 | Kartu Macet jenis lain (tanpa kabar, job Sidekick gagal, sumber selain Hermes Kanban) ikut punya aksi? | tidak; hanya dibuka seperti sekarang | pemilik |
| Q24 | Nama penulis komentar jawaban. Temuan: dari 766 komentar di papan host (12 penulis) tidak ada yang berpenulis `user` atau `owner`; 706 memakai nama profil yang ada | `[USUL]` U41: `owner` | pemilik |
| Q25 | Arah visual form, tombol, daftar kartu basi, dan halaman login (DBD §12) | batas teknis DBD §11 saja; tampilan belum dibangun | desainer |
| Q26 | Lanjut pada kartu Perlu keputusanmu (`needs_input`): boleh tanpa jawaban? | `[USUL]` U47: tidak; untuk kartu itu Lanjut membuka form Jawab. Lanjut tanpa jawaban hanya untuk kartu Macet yang diblokir dengan alasan lain, dan untuk kartu yang jawabannya sudah tercatat tetapi blokirnya belum terbuka (R51) | pemilik |

Butir uji teknis (pemutus maintainer): T-18 sampai T-23 di TRD §14.3.

## 30. v1.3 (01-12): kuota model dan worker tetap siap
Tanda seperti §16. Rujukan `path:baris` di bagian v1.3 semua dokumen menunjuk commit `8967875`. HASIL-SPIKE = catatan
spike baca-saja 01-12 dan RENCANA = rencana worker 30-11; keduanya disimpan di luar repo. v1.3 punya dua bagian:
(A) kuota model, (B) worker.

### 30.1 Masalah
(A) Kata pemilik 01-12: "bisa ga sih kita lihat quota penggunaan model? api atau oauth ? seperti quota tracker punya 9router?"
Lalu: "untuk kasus kita memang tinggal panggil 9router tapi public kan belum tentu setup nya seperti kita".

Temuan penyusun: `sidekick usage` (R36) hanya menghitung request dan token 9router hari ini (`cli/sidekick:1131`);
sisa kuota tidak ada di mana pun di Sidekick. Pada spike 01-12 jendela 7 hari Codex di host sudah terpakai 100% dan
login Claude Code di host sudah kedaluwarsa sejak 27-11; keduanya tidak terlihat dari Sidekick (HASIL-SPIKE).

(B) Temuan penyusun di worker (RENCANA, 30-11 23:42): update macOS otomatis menyala dan FileVault menyala, jadi
sesudah restart worker menunggu sandi dan tidak bisa dipakai; lid ditutup = tidur; beban 19–27 pada 10 inti saat CI;
disk sisa 28 GB dari 228 GB. Tidak satu pun tampil di Sidekick.

### 30.2 Tujuan terukur
| ID | Tujuan | Ukuran |
|---|---|---|
| G14 | Kuota terlihat tanpa bertanya dan tanpa login baru | untuk tiap CLI yang sudah login di sebuah Mac, persen terpakai dan waktu reset tampil di app host, app worker, dan web (di web untuk sesi yang masuk, K23), paling tua 2 × `quota.minutes`; nol layar login di Sidekick |
| G15 | Kuota tidak mengganggu yang lain | satu sumber gagal atau lambat: sumber lain, papan, dan siklus `watch` (AC19, ≤10 dtk) tidak berubah; berkas kredensial dan login CLI tidak berubah sesudah 100 kali baca |
| G16 | Worker yang tidak siap ketahuan sebelum job gagal | tiap keadaan R74–R77 dan R79 tampil paling lama 2 pembacaan kesehatan (10 menit) sesudah terjadi; satu pesan per kejadian, tidak berulang |
| G17 | Job `run` berlebih menunggu worker, tidak membebani host (K20, K21) | selama ada worker yang menyala: nol job jalan di host bertanda `all-busy`; job yang antre memegang slot paling lama 10 dtk sesudah slot itu kosong (kandidatnya terjangkau), menurut urutan masuk |
| G18 | Kuota hampir habis ketahuan tanpa membuka app (K20) | satu pesan Telegram paling lama 2 × `quota.minutes` sesudah sisa satu jendela turun di bawah 10%; nol pesan lagi untuk jendela itu sampai reset |
| G19 | Worker terjaga selama jadi worker dan tidak tertinggal terjaga sesudahnya (K25; setelannya mati secara bawaan sejak K27, menyala lagi sejak 1.3.1, §37) | dengan aturan R91 terpasang dan setelan otomatis dinyalakan: `disablesleep` 1 paling lama 2 × `pollSeconds` sesudah saklar worker menyala; 0 seketika saat app worker ditutup lewat menu, paling lama 2 × `pollSeconds` sesudah saklar dimatikan selagi worker terjangkau atau sesudah baterai di bawah 20% tanpa charger, dan paling lama 10 menit ditambah satu siklus sesudah host tidak terdengar; nol kejadian `disablesleep` 1 tanpa butir di kartu worker |

## 31. Kebutuhan v1.3 (lanjutan §24)
| ID | Kebutuhan | Prioritas |
|---|---|---|
| R64 | `sidekick quota [--json]`: laporan baca-saja kuota di Mac tempat ia dijalankan, semua peran (K18) | wajib |
| R65 | Sumber `codex`: login Codex CLI yang ada di mesin itu | wajib |
| R66 | Sumber `claude`: login Claude Code yang ada di mesin itu. Yang dibaca login OAuth; mesin yang Claude Code-nya masuk dengan cara lain tidak punya sumber ini (K26) | wajib |
| R67 | Sumber `openrouter` (U49, disetujui pemilik lewat K23): saldo kredit dari kunci API yang disimpan pengguna di Keychain Sidekick; mati sampai kunci itu disimpan | sebaiknya |
| R68 | Sumber `9router`: di luar lingkup v1.3 (K20), tidak dibangun. Sidekick jalan penuh tanpa 9router (K18) | di luar v1.3 |
| R69 | Deteksi otomatis: sumber yang loginnya tidak ada di mesin itu tidak tampil; tidak ada isian config yang wajib | wajib |
| R70 | Per mesin: tiap Mac membaca loginnya sendiri; host mengumpulkan hasil worker lewat ssh (K18) | wajib |
| R71 | Gagal lunak: sumber yang gagal tampil gagal dengan jam, sumber lain tetap tampil | wajib |
| R72 | Keadaan perlu-login: token tidak ada, kosong, kedaluwarsa, atau ditolak → teks buka CLI itu sekali; Sidekick tidak punya layar login | wajib |
| R73 | Token hanya dibaca, hanya dikirim ke penerbitnya, tidak pernah di-refresh dan tidak pernah disimpan Sidekick | wajib |
| R74 | Peringatan bila update macOS otomatis menyala di worker; Sidekick tidak mengubah setelan itu (K19 butir 1) | wajib |
| R75 | Tombol update saat worker diam (K19 butir 1). Batasnya (U55, K23): tombol menampilkan daftar update dan membuka Pengaturan Sistem di worker; Sidekick tidak memasang dan tidak me-restart | wajib |
| R76 | Telegram bila worker restart dan tertahan di layar FileVault (K19 butir 1); worker itu tercatat `locked`, bukan mati (U64, K24) | wajib |
| R77 | Worker terjaga saat lid tertutup (K19 butir 1), sejauh bisa tanpa sudo (TRD T-25). Caranya (U62, K24): `worker.keepAwake`, bawaan mati, hanya menahan tidur saat charger terpasang. Kalau tidak bisa: peringatan di kartu worker. Bagian K23 tentang tanpa aturan sudo kedua diganti K25: jalan utamanya sekarang R89–R91, dan `worker.keepAwake` tetap sebagai jalan tanpa sudo (TRD U78). Sejak K31 (v1.3.5): di baterai ia juga menahan selama ada job (R112, §41) | wajib |
| R78 | Batas beban: paling banyak `workers[].maxJobs` job bersamaan per worker, bawaan 2 (K19 butir 2, K20) | wajib |
| R79 | Kartu kesehatan worker: tekanan suhu, baterai, disk, beban, restart terakhir, versi macOS; lewat ambang (U56, K23; tanpa pembaca suhu U76, K24) → Telegram (K19 butir 3) | wajib |
| R80 | Statistik worker: jam terpakai per hari, job terberat, gagal dan berhasil, waktu host yang dihemat (K19 butir 4), ditampilkan sebagai jumlah durasi job di worker; kata dihemat tidak dipakai (U58, K23) | sebaiknya |
| R81 | App worker ikut diperbarui saat host dirilis (K19 butir 5). Caranya (U57, K23): host memberi tahu versi berbeda; tombol di host menyalin bundel ke worker saat diam, atas klik pemilik; tidak ada yang otomatis. Catatan build (`[USUL]`, TRD U57): app worker yang sedang jalan ikut ditutup lalu dibuka lagi; sejak perbaikan 03-12 penutupan itu tidak melepas tidur worker yang sedang dipegang Sidekick | sebaiknya |
| R82 | Pembaca suhu opsional (K19): tanpa skrip, tanda perlambatan macOS tanpa sudo; dengan skrip, tekanan suhu dan daya. Tombol aktifkan memakai jendela sandi admin macOS | sebaiknya |
| R83 | Interval: tiap sumber ditanya paling sering sekali per `quota.minutes` (`[USUL]` U51: 5), berapa pun pemanggilnya | wajib |
| R84 | Kuota tampil di app host, app worker, dan halaman web (K18); di web hanya untuk sesi yang masuk (U53, K23) | wajib |
| R85 | Antre (K20, K21): job `run` yang datang saat semua slot worker yang menyala terisi menunggu gilirannya dan tidak jalan di host; giliran menurut waktu masuk. Semua worker mati → host, seperti v1.2. `claim` tidak antre kecuali dipanggil dengan `--wait`: saat penuh ia keluar 1 seketika, seperti v1.0; begitu juga saat slot yang kosong sudah menjadi giliran `run` yang antre (K22) | wajib |
| R86 | Batas tunggu (U72, disetujui pemilik lewat K21): job yang antre lebih lama dari `queue.waitMinutes` (bawaan 60) tidak dijalankan, tercatat, dan diberitahukan. Worker yang ditunggu mati atau dimatikan → job itu diperlakukan seperti job yang baru datang | wajib |
| R87 | Antrean tampil di app host dan halaman web: job apa, menunggu worker mana, sejak kapan, urutan ke berapa (K20) | wajib |
| R88 | Notifikasi kuota (K20): sisa satu jendela di bawah `quota.lowPct` (bawaan 10) → satu pesan Telegram; tidak diulang untuk jendela itu sampai reset | wajib |
| R89 | Tidur worker (K25; bawaan diganti K27): setelan di app worker, otomatis atau mati (bawaan sejak K27; K25 menulis otomatis sebagai bawaan; sejak 1.3.1 bawaannya otomatis lagi, §37). Otomatis: saklar worker menyala → `pmset -a disablesleep 1`; saklar dimatikan atau app worker ditutup → `pmset -a disablesleep 0`. Sejak K31 (v1.3.5): saklar menyala saja tidak cukup, worker harus dicolok atau sedang memegang job (R111, §41) | wajib |
| R90 | Pengaman tidur worker (K25): baterai di bawah 20% dan tidak dicolok → `disablesleep 0` dan satu Telegram; tiap app worker mulai, `disablesleep` 1 padahal saklar worker mati → dikembalikan ke 0; kartu kesehatan worker menampilkan tidur dimatikan selama `disablesleep` 1, juga saat dipasang di luar Sidekick. Dua yang pertama hanya berlaku selama setelan R89 menyala (bawaan mati, K27; menyala sejak 1.3.1); yang ketiga selalu, dan sejak 1.3.2 tidak dihitung peringatan selama Sidekick yang memegangnya (§37) | wajib |
| R91 | Akses root untuk R89 (K25): satu aturan sudo yang hanya mengizinkan `/usr/bin/pmset -a disablesleep 0` dan `/usr/bin/pmset -a disablesleep 1`, dipasang atas klik pemilik lewat jendela sandi admin macOS (pola R82). Tanpa aturan itu Sidekick tidak mengubah apa pun dan hanya memperingatkan (perilaku K23) | wajib |

## 32. Lingkup v1.3
- Masuk: R64–R67 dan R69–R91 di host dan worker.
- Perubahan lingkup atas K25 (temuan penyusun): butir Di luar di bawah dulu memuat seluruh setelan daya worker. Satu
  setelan sekarang masuk: `disablesleep`, lewat R89–R91. R91 menambah perintah `sudo -n` kedua yang dipatok dan
  jendela sandi admin kedua; R48 dan AC27 (tanpa sudo) tetap berlaku untuk `clean`. Host sekarang menulis satu berkas
  kecil ke worker di luar job (keadaan saklar, TRD U77).
- Perubahan lingkup atas K18 dan K19 (temuan penyusun, bukan dicoret diam-diam): TRD §4 tetap berlaku untuk
  penyimpanan (tidak ada token yang disimpan), tetapi CLI Sidekick sekarang membaca token login alat lain sesaat
  (TRD §15.4); butir Di luar §13 tentang angka waktu dihemat tetap berlaku: R80 menampilkan jumlah durasi job di
  worker dengan nama itu, bukan angka dihemat (Q39, K23); R82 menambah satu perintah `sudo -n` yang dipatok dan
  satu jendela sandi admin, sedangkan R48 dan AC27 (tanpa sudo) tetap berlaku untuk `clean`.
- Perubahan lingkup atas K20 (temuan penyusun): R19 (satu job per worker) menjadi `maxJobs` dengan bawaan 2. Butir
  Di luar §5 tentang antrean sekarang masuk, dan bagian R18 tentang semua worker sibuk → host diganti R85.
  Akibatnya AC7 (job ketiga jalan di host) dan AC8 (`run` berikutnya jalan di host bertanda `all-busy`,
  `docs/SPEC-v1.md:284`) hanya berlaku dengan `maxJobs` 1 dan `queue.waitMinutes` 0. Tidak berubah: semua worker
  mati → host, dan sinkron gagal → host. Kontrak job luar (R21: `claim` dan `release`) juga tidak berubah (K21).
- Di luar: login, logout, atau refresh akun dari Sidekick; sumber `9router` (R68, K20) dan membaca token dari DB
  9router; riwayat kuota dan grafik; perkiraan kapan kuota habis; memilih model atau memindah job berdasarkan kuota;
  provider selain yang disebut R65–R67; prioritas job, membatalkan job antre dari app atau web, antrean yang
  bertahan sesudah host restart, dan batas job di host; mengubah setelan update atau FileVault worker, dan setelan
  daya worker selain `disablesleep` (R89);
  membuka FileVault dari jauh; alat MCP untuk kuota dan kesehatan; pembaca suhu di host (RENCANA: belum perlu).
- TERBUKA: D-36 (desainer) untuk R89–R91, dan bagian build yang belum dinilai desainer (pesan Telegram, empat
  keadaan kuota, aksi update di kartu worker; DBD §14). Review desainer atas tangkapan build jalan 03-12: sepuluh
  temuan, semuanya diperbaiki dan lulus cek ulang. TRD T-35 tetap terbuka: v1.3 dirilis dengan tidur worker mati
  secara bawaan (K27). Arah, letak, dan rupa
  dijawab desainer 02-12, sisanya lewat tambahan brief pada hari yang sama. Q31, Q33–Q35, dan Q37–Q41 dijawab
  lewat K23; bagian Q37 diganti K25; Q45 dijawab lewat K26: kuota Claude tidak ditampilkan di mesin pemilik.

## 33. Kriteria penerimaan v1.3
Semua dengan provider, Keychain, dan worker tiruan (IPD), kecuali disebut lain.
- AC43 (R64, R65): `auth.json` karangan dan server tiruan yang menjawab bentuk HASIL-SPIKE → `quota --json` memuat
  sumber `codex` `ok` dengan jendela `5h` dan `7d`, `usedPct`, `resetAt` ISO, dan `limited` (BSD §9.2).
- AC44 (R66, R72): dari Keychain tiruan dan `.credentials.json`, dipakai yang `expiresAt`-nya terbaru; keduanya
  kedaluwarsa → `state` `login` dan nol permintaan HTTP (`[USUL]` U52); jawaban 401 → `login`. Butir Keychain ada,
  `quota.keychain` mati, dan berkas tidak ada → `state` `permit` dan isi butir tidak diminta (U67, K23).
  Catatan build (`[USUL]`, TRD §15.7 butir 3): berkas yang ada tetapi kedaluwarsa juga memberi `permit` selama isi
  butir belum boleh dibaca; keduanya kedaluwarsa → `login` baru berlaku sesudah izin diberi.
- AC45 (R69, R71): tanpa berkas dan tanpa entri Keychain, sumber itu tidak ada di `sources[]`. Satu sumber menjawab
  500 atau melewati batas waktu → sumber itu `error`, yang lain `ok`, exit 0.
- AC46 (R73): token uji tidak muncul di argv proses mana pun, di log, di bawah folder state, di `board.json`, atau
  di jawaban server web; id akun dan email dari jawaban provider juga tidak.
- AC47 (R73): server tiruan tidak menerima satu pun permintaan selain GET ke jalur kuota; sha256 `auth.json` dan
  `.credentials.json` sama sebelum dan sesudah; Keychain tiruan hanya menerima perintah baca.
- AC48 (R83): dua `quota` dalam `quota.minutes` → server tiruan menerima satu permintaan per sumber.
- AC49 (R70): worker tiruan dengan `auth.json` sendiri → `machines[]` host memuat worker itu; worker off → isian
  terakhir dengan `state` `off`.
- AC50 (R84): `board.json` memuat `quota`; dengan `web.login` mati, salinan publik tidak memuatnya (U53, K23).
  Tampilan bisa dipakai dengan keyboard, berlabel VoiceOver, kontras ≥ 4,5:1, keadaan tidak hanya lewat warna.
- AC51 (R74–R76, R79): worker tiruan dengan update otomatis menyala → `health.autoUpdate` true dan satu peringatan;
  tidak ada perintah tulis setelan yang terkirim. `health updates` hanya mengirim `softwareupdate -l`: tidak ada
  perintah pasang atau restart yang terkirim (U55, K23). Lewat ambang (U56) → satu pesan Telegram, siklus berikut nol.
  Worker tiruan yang menjawab ping tetapi menolak ssh berkunci → `reason` `locked`, bukan `unreachable`, dan satu
  pesan (U64, K24). Catatan build (`[USUL]`, TRD §15.7 butir 7): ping tidak dipakai; syaratnya worker itu pernah
  menjawab ssh dengan kunci yang sama.
- AC52 (R78): tanpa `maxJobs` di config → dua `claim` pada satu worker berhasil dan `status` menulis `running` 2,
  `maxJobs` 2, `busy` true; dengan `maxJobs` 1 yang kedua tidak mendapat slot. Dua worker dan dua `run` bersamaan →
  tetap jatuh ke worker berbeda (bagian pertama AC7).
- AC53 (R79, R82): tanpa skrip suhu, `health.thermal.source` `pmset` dan `sudo` tidak dipanggil; dengan skrip tiruan,
  satu-satunya argv sudo = `-n /usr/local/sbin/sidekick-suhu`. Dengan `pmset` tiruan yang mencatat peringatan,
  `thermal` masuk `warn[]` (U76, K24).
- AC54 (R80): `stats --json` dari `jobs.jsonl` karangan = jam per hari, job terlama, gagal, dan berhasil yang sama
  dengan hitungan tangan.
- AC55 (R85): semua slot terisi → `run` berikutnya tidak menulis baris mulai dan tidak jalan di host; ia ada di
  `queue[]` pada `status --json`. Satu slot dilepas → job itu memegang slot paling lama 10 dtk kemudian dan jalan di
  worker itu; `waitMs` terisi dan `durationMs` tidak memuat waktu tunggu. Dua job antre → yang masuk lebih dulu
  mendapat slot lebih dulu.
- AC56 (R85, K21, K22): `claim` saat semua slot terisi exit 1 seketika dan tidak menulis tiket, seperti v1.2,
  dan menambah satu baris ke `state/claim-busy.log` (U75, K24);
  `claim --wait` menunggu dan mencetak id sesudah `release`. Slot kosong yang sedang ditunggu `run` yang antre →
  `claim` tanpa `--wait` exit 1 (K22). `clean` dan `parity` tidak pernah menunggu dan tidak jalan selama ada slot
  terisi atau job antre untuk worker itu; AC13 dan AC23 tetap lulus.
- AC57 (R86): batas tunggu lewat → `run` exit 4 dan perintahnya tidak dijalankan di mesin mana pun, satu baris
  berstatus `expired`, satu pesan Telegram; `claim --wait` exit 1. Pemanggil mati selagi antre → tiketnya hilang dan
  giliran berikutnya maju.
- AC58 (R86): worker yang ditunggu dimatikan atau tak terjangkau → masih ada kandidat lain yang menyala: job tetap
  antre dengan urutan yang sama; tidak ada: `run` jalan di host bertanda `all-off`, `claim --wait` exit 1. Dengan
  `queue.waitMinutes` 0 dan `maxJobs` 1, AC7 dan AC8 lulus seperti di v1.2.
- AC59 (R87): `board.json` memuat `queue[]` dan, per worker, `running`, `maxJobs`, `waiting`; app host dan halaman
  web menampilkan tiap job antre dengan urutan dan sejak kapan. Aksesibilitas seperti AC50.
- AC60 (R88): satu jendela dengan sisa 9% → satu pesan Telegram berisi mesin, sumber, jendela, sisa, dan waktu
  reset; siklus berikut dengan nilai yang sama → nol; sesudah `resetAt` lewat dan sisa turun lagi di bawah ambang →
  satu pesan lagi. Sisa 10%, sumber `error`, mesin `off`, atau `quota.lowPct` 0 → nol. Pesan tidak memuat token,
  email, atau id akun.
- AC61 (R89, R91): di worker tiruan dengan aturan terpasang (tiruan `sudo` menerima dua argv R91), setelan otomatis,
  dan keadaan saklar dari host menyala serta baru → `awake` memanggil `sudo -n /usr/bin/pmset -a disablesleep 1`
  tepat sekali; panggilan berikut dengan keadaan sama → nol panggilan sudo. Saklar mati, keadaan saklar lebih tua
  dari 10 menit, atau berkasnya tidak ada → `disablesleep 0`. `awake off` → 0. Setelan mati → nol panggilan sudo
  dalam keadaan apa pun; config tanpa kunci `worker.disableSleep` = setelan mati (bawaan, K27; DIGANTI di 1.3.1: tanpa kunci = otomatis, dan mati = `false` tertulis, §37), juga dengan aturan
  terpasang dan saklar menyala. Tanpa aturan → tidak ada yang berubah, exit 0, dan keluaran menyebut aturan belum dipasang.
  Sepanjang uji, argv sudo yang tercatat hanya dua argv R91.
- AC62 (R90): baterai tiruan 19% tanpa charger dengan saklar menyala → `awake` pertama hanya mencatat `reason`
  `battery`, `awake` berikutnya → `disablesleep 0`; charger terpasang → 1 lagi.
  `awake` pertama dengan `disablesleep` 1 dan saklar mati → 0. Di host: `health` melapor `sleepDisabled` true → butir
  itu ada di `warn[]`, dengan setelan mati atau tanpa aturan sekalipun (sejak 1.3.2 hanya kalau `sleepAuto` false, §37); satu pesan Telegram hanya kalau `sleepAuto`
  false, siklus berikut nol (TRD U79). Baterai lewat ambang → satu pesan (butir `battery`, AC51).
- AC63 (R91): `awake rule` mencetak tepat satu baris: id angka akun itu dan dua perintah R91, tanpa wildcard; baris
  itu lulus `visudo -cf`. Dengan tangan di worker pemilik (jendela sandi tidak bisa ditiru, TRD T-35): berkas
  terpasang milik root bermode 440; batal di jendela sandi → tidak ada berkas; baris yang diubah satu huruf ditolak
  pemasang; sesudah terpasang, `sudo -n` untuk `pmset` dengan argumen lain ditolak.

## 34. Keputusan pemilik v1.3
- K18 (01-12) Pemilik bertanya: "jadi kita nanya langsung? misal user pakai codex sidekick mengambil datanya dari codex langsung begitu kan? tanpa login chatgpt lagi?"
  Penyusun menjawab ya; pemilik: "gas". Tempat tampil: "muncul di apps kita, di host, worker dan di hp (web)".
  Artinya (ringkasan penyusun): kuota dibaca dari login CLI yang sudah ada di tiap Mac (claude, codex), plus sumber
  opsional; tanpa login baru; tampil di app host, app worker, dan web HP. 9router = sumber opsional, bukan syarat.
- K19 (30-11) Atas lima butir usulan worker pemilik menjawab "gas masukan ke rencana".
  Atas pembaca suhu: "oke buat script sudo nya aku beri akses", lalu "oke masukan fiturnya".
  Lima butir itu (teks penyusun) = R74–R81; pembaca suhu = R82, opsional untuk rilis publik.
  Istilah: "kita pakai istilah host dan worker saja".
- Wewenang (01-12, pilihan yang diklik pemilik). Dokumen: "Ya, kamu setujui sendiri; kirim ringkasan saja".
  Rilis: "Ya, rilis v1.2 dan v1.3 langsung setelah tes lulus".
  Menurut RENCANA: butir TERBUKA diputuskan memakai pilihan paling aman dan dicatat sebagai keputusan sementara;
  rilis dilakukan saat CI kosong; untuk desain pemilik memilih brief desainer lebih dulu, jadi layar baru dibangun
  sesudah brief ada dan logika CLI serta web boleh jalan duluan. Tetap butuh pemilik: uji tombol suhu (jendela sandi).
- K20 (01-12) Jawaban pemilik atas butir terbuka §36, satu pesan empat baris, disalin apa adanya:
  ```
  "Q27 terima
  Q32 2 antre
  Q30 tidak
  Q28 10% telegram"
  ```
  Tafsiran penyusun, bukan kata pemilik:
  - Q27: risiko endpoint tidak resmi diterima. Fitur kuota menyala, dan rilis publik v1.3 tidak lagi menunggu
    jawaban itu: Q42 dan U69 gugur, rilis mengikuti Wewenang di atas.
  - Q32: `maxJobs` bawaan 2; job berlebih antre, tidak jatuh ke host (R78, R85). Jawaban itu tidak menyebut batas
    tunggu, nasib job sesudah batas itu, keadaan worker mati selagi antre, dan apakah `claim` ikut antre. Keempatnya
    diisi usulan penyusun (R86, Q43, Q44) dan dijawab pemilik di K21.
  - Q30: sumber `9router` tidak dibangun; R68 keluar dari lingkup v1.3 dan U50 gugur. Bagian K18 yang lain tidak
    berubah: Sidekick tetap jalan penuh tanpa 9router.
  - Q28: notifikasi saat sisa kuota satu jendela di bawah 10%, dikirim ke Telegram (R88). Kata telegram dibaca juga
    sebagai jawaban Q29: kuota ikut ke Telegram sebagai kejadian, sekali per jendela per reset; ringkasan harian
    tidak berubah.
- K21 (01-12) Jawaban pemilik atas usulan penyusun untuk Q43 dan Q44 (§36), disalin apa adanya: "aku ikut saran mu".
  Isi usulan yang disetujui, bukan kata pemilik:
  - Q44: `claim` tidak antre secara bawaan. Kontrak v1.0 tetap: keluar 1 seketika saat worker penuh. `claim --wait`
    ditambahkan sebagai pilihan. Antre berlaku untuk `run`. Dasarnya T-33 (TRD §15.3): pemanggil `claim`
    satu-satunya di host adalah supervisor runner CI, yang memotong `claim` sesudah 60 dtk dan menjalankan job CI di
    host sendiri kalau worker penuh. `claim` yang antre hanya menunda job CI 60 dtk dan meninggalkan tiket yatim.
    Manfaat K20 untuk job CI datang dari `maxJobs` 2. Ini menggantikan usulan semula di U73 (`claim` ikut antre),
    yang ditulis sebelum skrip itu dibaca.
  - Q43: U72 diterima. `queue.waitMinutes` 60; lewat batas itu job tidak dijalankan, tercatat `expired`, satu pesan
    Telegram, tidak jatuh ke host. Worker yang ditunggu mati selagi antre → `run` jatuh ke host.
- K22 (01-12) Jawaban pemilik atas usulan penyusun untuk rincian U73 dan batasan job CI (TRD §15.6), disalin apa
  adanya: "gaa". Dibaca sebagai setuju; pembacaan itu tafsiran, bukan kata pemilik.
  Isi usulan yang disetujui, bukan kata pemilik:
  - U73: `claim` tanpa `--wait` keluar 1 seketika juga saat slot yang kosong sudah menjadi giliran `run` yang antre.
    Bagi job CI itu sama dengan worker penuh: ia jalan di host (AC56).
  - Batasan TRD §15.6, job CI jatuh ke host saat semua slot terisi, diterima untuk sementara dan diukur dua minggu
    dari baris `all-busy` di log. Ambang tinjau ulang: lebih dari 10% job `claim` jatuh ke host karena penuh. Bila
    ambang itu lewat ada dua opsi untuk ditinjau, belum dipilih: pertama `maxJobs` 3 bila RAM worker cukup, kedua
    supervisor CI memakai `claim --wait` dengan batas di bawah 60 dtk. Pengukurannya TERBUKA sebagai T-34 (TRD
    §15.3).

  Temuan penyusun sesudah jawaban itu: baris `all-busy` tidak memuat job `claim` (§35), jadi sumber angka untuk
  pengukuran itu ikut TERBUKA di T-34. Sumber angka itu dijawab lewat K24 (U75).
- K23 (01-12) Jawaban pemilik atas lembar saran penyusun untuk sembilan butir §36 (Q31, Q33, Q34, Q35, Q37, Q38, Q39,
  Q40, Q41), disalin apa adanya: "ikut saran".
  Isi usulan yang disetujui, bukan kata pemilik:
  - Q31: U49 diterima. Sumber `openrouter` dibangun di v1.3, mati sampai pengguna menyimpan kunci (R67).
  - Q33: U55 diterima. Tombol update hanya menampilkan daftar update dan membuka Pengaturan Sistem di worker;
    Sidekick tidak memasang dan tidak me-restart (R75).
  - Q34: U56 diterima. Ambang kesehatan worker: disk < `clean.thresholdGB`; tekanan suhu Heavy ke atas; baterai < 20%
    dan tidak dicolok; update otomatis menyala; restart sejak siklus lalu (R79).
  - Q35: U57 diterima. Host hanya memberi tahu versi berbeda; tombol di host menyalin bundel ke worker saat diam,
    atas klik pemilik; tidak ada yang otomatis (R81).
  - Q37: diterima. Bila T-25 menunjukkan tanpa sudo tidak bisa, cukup peringatan di kartu worker; tidak ada aturan
    sudo kedua (R77). Bagian tidak ada aturan sudo kedua DIGANTI K25 (02-12); bagian cukup peringatan tetap berlaku
    selama aturan R91 belum dipasang.
  - Q38: diterima. Kuota tidak tampil di ikon menu bar; R16 tidak berubah.
  - Q39: U58 diterima. Yang tampil = jumlah durasi job yang jalan di worker, dengan nama yang mengatakan itu; kata
    dihemat tidak dipakai (R80).
  - Q40: U67 diterima. Dialog Keychain hanya dipicu pengguna lewat satu tombol atau `quota --keychain`; proses latar
    dan ssh tidak pernah memicunya; `.credentials.json` dibaca otomatis (R66).
  - Q41: U53 diterima. Kuota tidak tampil saat `web.login` mati; salinan publik `board.json` tanpa `quota` dan tanpa
    kesehatan worker (R84).

  Akibat yang dicatat penyusun, bukan kata pemilik:
  - Q33 dan Q39 menyempitkan dua butir K19: tombol pasang update menjadi tombol periksa, dan waktu host yang
    dihemat menjadi jumlah durasi job di worker.
  - Q41: `web.login` bawaannya mati (`cli/sidekick:1376`), jadi di pemasangan bawaan kuota tidak tampil di halaman
    web. Bagian K18 tentang HP terpenuhi sesudah `web.login` dinyalakan; di host pemilik setelan itu sudah menyala
    (dibaca 02-12).
  - Q40: perilaku dialog Keychain belum diuji (TRD T-27). Q34: tanpa pembaca suhu, tingkat Heavy tidak terbaca;
    padanannya U76 (BSD §9.4), disetujui lewat K24.
- K24 (02-12) Jawaban pemilik atas lembar saran penyusun untuk empat usulan (U62, U64, U75, U76) dan dua pilihan
  desain, disalin apa adanya: "ikut saran".
  Isi usulan yang disetujui, bukan kata pemilik:
  - U75 diterima. `claim` yang keluar 1 karena penuh menulis satu baris ke `state/claim-busy.log`; itu sumber
    angka T-34 dan T58.
  - U62 diterima. App mode worker memegang `caffeinate -s -w <pid app>` selama `worker.keepAwake` (bawaan false).
    Batasnya: `-s` hanya berlaku saat charger terpasang (R77).
  - U64 diterima. Worker yang menjawab ping tetapi ssh berkuncinya ditolak sesudah restart → `reason` `locked`
    (tertahan FileVault), bukan mati (R76).
  - U76 diterima. Dengan `thermal.source` `pmset`, `thermal` masuk `warn[]` saat `level` `warning` (R79).
  - Selera desain (pilihan desainer, disetujui pemilik): Kuota dan Worker menjadi butir sidebar sendiri (7 butir),
    bukan di Ringkasan; job kedaluwarsa memakai warna `warn` (jingga), bukan merah (DBD D-20, D-28, D-35).

  Catatan penyusun, bukan kata pemilik:
  - U75: baris yang sama ditulis saat `claim` keluar 1 karena slot kosong sudah giliran `run` (alasan `turn`, BSD
    §9.6); menurut K22 itu sama dengan penuh bagi job CI, jadi ikut dihitung di T-34.
  - U64 dan U76 disetujui sebelum diuji: T-26 (apakah tertahan FileVault terbedakan dari kunci ssh yang salah) dan
    T-31 (bentuk keluaran `pmset -g therm` saat ada peringatan) tetap TERBUKA. U62 tetap menunggu T-25.
- K25 (02-12) Pemilik bertanya: "boleh tidak ada pengaturan di macbook air or pro nanti untuk on dan off disable sleep atau auto on disble sleepnya saat sidekick aktif dia menjadi worker? macbook jika disable sleep aktif kan bahaya jika pengguna lupa mematikan itu"
  Penyusun mengusulkan isi di bawah; pemilik: "gas".
  K25 MENGGANTI sebagian K23 butir Q37: bagian tidak ada aturan sudo kedua tidak berlaku lagi. Yang tetap dari butir
  itu: selama aturan R91 belum dipasang, cukup peringatan di kartu worker.
  Isi usulan yang disetujui, bukan kata pemilik:
  - Setelan di app worker, nama kerja Tahan tetap bangun saat jadi worker: otomatis (bawaan) atau mati. Bagian
    bawaan ini DIGANTI K27 (03-12): bawaannya mati. Otomatis:
    saklar worker menyala → `pmset -a disablesleep 1`; saklar dimatikan atau app worker ditutup →
    `pmset -a disablesleep 0` (R89). Bagian saklar menyala → 1 DIGANTI K31 (04-12): hanya saat worker dicolok
    atau selama ada job (§41).
  - Pengaman (R90): baterai di bawah 20% dan tidak dicolok → `disablesleep 0` dan satu Telegram; tiap app worker
    mulai, `disablesleep` 1 padahal saklar worker mati (sisa crash) → dikembalikan ke 0; kartu kesehatan worker
    menampilkan tidur dimatikan selama aktif, sebagai butir `warn[]` baru, termasuk saat `disablesleep` dipasang di
    luar Sidekick.
  - Akses root (R91): satu aturan sudo sempit yang hanya mengizinkan `/usr/bin/pmset -a disablesleep 0` dan
    `/usr/bin/pmset -a disablesleep 1`, dipasang atas klik pemilik (pola aturan pembaca suhu, R82). Tanpa aturan
    itu: hanya peringatan (perilaku K23).
  - Hubungan dengan `worker.keepAwake` (U62, K24) diserahkan ke penyusun; pilihannya TRD `[USUL]` U78: tidak
    digabung, `worker.keepAwake` tetap sebagai jalan tanpa sudo.

  Catatan penyusun, bukan kata pemilik:
  - Saklar worker hidup di host (`cli/sidekick:368`–`377`) dan worker tidak mengetahuinya. Host memberi tahu worker
    lewat satu berkas kecil; worker yang tidak mendengar host lebih dari 10 menit melepas sendiri (TRD U77). Itu
    menutup kasus laptop dibawa pergi tanpa mematikan saklar.
  - Bawaan otomatis tidak berbuat apa-apa sebelum aturan R91 dipasang, jadi memasang v1.3 tidak mengubah worker.
    (Bawaan itu diganti K27: mati.)
  - Sidekick tidak bisa membedakan sisa crash dari `disablesleep` yang dipasang pengguna sendiri. Dengan setelan
    otomatis dan aturan terpasang keduanya dikembalikan ke 0 saat saklar mati, dan itu dicek tiap siklus, bukan hanya
    saat app mulai. Di worker pemilik `disablesleep` sudah 1 sebelum fitur ini ada (uji 02-12, TRD T-25); sesudah
    aturan dipasang, Sidekick yang memegangnya. Dengan setelan mati Sidekick tidak menyentuhnya.
  - Butir `warn[]` ada selama `disablesleep` 1, jadi worker yang menyala dengan setelan otomatis selalu punya satu
    butir di kartunya. Supaya itu tidak menjadi pesan tiap kali saklar menyala, Telegram untuk butir ini hanya
    dikirim kalau bukan Sidekick yang sedang memegangnya (TRD `[USUL]` U79); rupanya di kartu: DBD D-36.
  - Yang tidak tertutup: app worker yang mati tanpa sempat melepas (crash, paksa keluar) meninggalkan `disablesleep`
    1 dan pengaman baterai tidak jalan sampai app mulai lagi. Host hanya memperingatkan; ia tidak melepasnya dari
    jauh (TRD §15.6).
  - `disablesleep` tidak ada di halaman man `pmset`. Dasar bahwa ia menahan tidur saat lid tertutup, juga saat
    memakai baterai: pengamatan 10 menit di worker pemilik (TRD T-25).
- K26 (02-12) Atas Q45 (sumber `claude` di mesin pemilik; tiga pilihan di §36) pemilik menjawab: "a".
  Isi usulan yang disetujui, bukan kata pemilik:
  - Pilihan (a): kuota Claude tidak ditampilkan di mesin pemilik. Sumber `claude` di config pemilik dimatikan, jadi
    tidak ada keadaan perlu login yang tampil terus.
  - Adaptor `claude` (R66) dan kunci `quota.claudeConfigDir` tetap ada, untuk pengguna yang Claude Code-nya masuk
    lewat OAuth.

  Dasar (uji 02-12, rincian TRD §15.3 butir T-24; ringkasan penyusun):
  - Claude Code sehari-hari di kedua Mac masuk lewat `apiKeyHelper` ke proksi lokal, bukan OAuth.
  - Login OAuth terpisah di folder config sendiri terbaca (T-24), tetapi token aksesnya kedaluwarsa ±8 jam sesudah
    login, dan perintah status login CLI itu, yang tidak memanggil model, tidak memperbaruinya. Login jangka
    panjangnya sendiri berlaku ±4 minggu.
  - Jadi pilihan (b) berarti sumber itu kembali perlu login ±8 jam sesudah tiap pembaruan token. Memperbaruinya
    butuh satu panggilan model lewat CLI itu, yang memakai kuota yang hendak ditampilkan, atau Sidekick me-refresh
    sendiri, yang dilarang R73. Yang teruji hanya bahwa perintah status tidak memperbarui; panggilan model tidak
    diuji.

  Catatan penyusun, bukan kata pemilik:
  - Dimatikan = `claude` di `quota.exclude[]` (BSD §9.1), di config host dan di config worker, karena tiap mesin
    membaca config-nya sendiri. Di worker kunci itu diubah lewat CLI: app worker tidak punya isian kuota. Di host
    sudah dipasang (dibaca penyusun 03-12 pagi: config host memuat `claude` di `quota.exclude[]`, dan isian
    mesin host di `state/quota.json` hanya memuat sumber `codex`). Config worker tidak dibaca; isian worker di
    berkas itu berkeadaan `off` tanpa sumber. Langkahnya di IPD, urutan U68 langkah 2.
  - Tanpa itu sumbernya tetap muncul di kedua Mac sebagai perlu izin atau perlu login: sisa login lama masih ada di
    tempat bawaannya (dicek penyusun di host sesudah K26: berkas dan butir Keychain ada; isinya tidak dibaca).
  - Yang disetujui hanya untuk mesin pemilik. Bawaan produk tidak berubah: `quota.exclude[]` kosong, dan pengguna
    dengan login OAuth melihat kuota Claude tanpa mengisi apa pun (R69).
  - Cara kerja `quota.claudeConfigDir` adalah keputusan maintainer saat membangun, dicatat di TRD U80. Kunci itu
    tidak dipakai di mesin pemilik.
- K27 (03-12) Atas pertanyaan cara rilis v1.3 pemilik memutuskan: "rilis sekarang".
  Bagian bawaan K27 DIGANTI di 1.3.1 (03-12 malam, sesudah T-35 dijalankan): bawaannya menyala lagi (§37).
  K27 MENGGANTI bagian bawaan K25: K25 menulis setelan tidur worker otomatis sebagai bawaan; sejak K27 bawaannya
  mati. Yang tetap dari K25: setelan itu sendiri, tiga pengamannya, dan aturan sudo sempit (R89–R91).
  K27 juga mengganti syarat rilis yang ditulis penyusun di TRD T-35 sejak K25 (bagian tidur worker tidak dirilis
  sebelum T-35 butir (a) dan (b) lulus): bagian itu ikut dirilis, dalam keadaan mati.
  Isi usulan yang disetujui, bukan kata pemilik:
  - v1.3 dirilis sebelum T-35 diuji di worker.
  - `worker.disableSleep` bawaan menjadi `false`: tidur otomatis K25 mati sampai pengguna menyalakannya sendiri,
    lewat setelan di app worker atau lewat config, dan tetap dengan aturan sudo sempit (R91).
  - T-35 tetap TERBUKA dan menjadi syarat sebelum bawaan itu dinyalakan di rilis berikutnya.

  Catatan penyusun, bukan kata pemilik:
  - Pertanyaannya tidak bernomor di §36. Asalnya temuan penyusun pada revisi K26: kode tidur worker ada di build
    yang sama dengan sisa v1.3, jadi syarat T-35 menahan seluruh rilis (IPD). Bagaimana pertanyaan itu diajukan ke
    pemilik dan pilihan apa yang ditawarkan tidak dilihat penyusun; isi di atas disalin dari pesan tugas.
  - Akibat bagi pengguna v1.3: worker berlid tertutup tetap tidur seperti di v1.2, kecuali setelan itu dinyalakan
    dan aturannya dipasang. Sampai itu yang ada peringatan di kartu worker (perilaku K23) dan `worker.keepAwake`,
    yang hanya menahan tidur saat dicolok (U62).
  - Dengan bawaan mati, Sidekick tidak pernah memanggil sudo di worker yang belum menyalakan setelan itu, juga
    kalau aturannya sudah terpasang dan saklar menyala (AC61). Butir tidur dimatikan di kartu worker (R90) tidak
    bergantung pada setelan itu dan tetap jalan.
  - Menyalakan setelan itu sebelum T-35 lulus = memakai jalan yang, menurut laporan build dan butir uji, belum
    dijalankan di Mac sungguhan mana pun: ia baru lulus dengan tiruan. Yang belum terlihat: bentuk `pmset -g` saat
    nilainya 0, kecocokan aturan `#<uid>` di `sudo` macOS, dan kait keluar app (TRD T-35). Temuan penyusun:
    dokumentasi pengguna (di `72e3c5a`) menulisnya sebagai belum diuji di semua Mac; kata itu lebih lunak daripada
    keadaannya. Mengubah kata itu bukan bagian revisi dokumen ini.
  - K27 menjadikan T-35 syarat, bukan jadwal: rilis mana yang menyalakan bawaan itu lagi tidak ditetapkan.
    Temuan penyusun untuk saat itu: app hanya menulis kunci itu saat nilainya `true`, jadi pengguna yang sengaja
    memilih mati tidak terbedakan dari yang belum pernah menyetel; kalau bawaan dibalik, pilihan mati mereka ikut
    berubah menjadi otomatis (TRD §15.6).
  - Keadaan build saat K27 ditulis: TRD §15.7 butir 16.

## 35. Temuan penyusun yang mengubah rancangan (rincian TRD §15.2)
- Endpoint kuota Codex dan Claude tidak terdokumentasi resmi. Codex menjawab 200 dengan token yang terakhir
  di-refresh 8 hari sebelumnya; Claude belum pernah teruji sukses karena login di host kedaluwarsa (T-24; teruji
  sukses 02-12, lihat butir uji 02-12 di bawah).
- Refresh oleh Sidekick memutar refresh token dan bisa memutus login CLI, jadi keadaan perlu-login tidak bisa
  dipulihkan Sidekick (R72, R73).
- 9router hanya memberi kuota kepada sesi dashboard; kunci API-nya ditolak. Tanpa sandi dashboard atau membaca DB,
  sumber itu tidak bisa dibangun. Pemilik memutuskan tidak dibangun (K20).
- Membaca Keychain milik app lain memunculkan dialog izin macOS sekali per app pembaca; lewat ssh tidak ada sesi
  layar untuk menampilkannya (belum diuji, T-27). Karena itu tiap Mac membaca sendiri, host hanya mengambil hasilnya
  (TRD U54), dan butir Keychain baru dibaca sesudah pengguna memintanya (TRD U67).
- Jawaban Codex memuat email dan id akun (terlihat di salinan spike). Sidekick hanya boleh meneruskan field yang
  disebut BSD §9.2.
- RENCANA menulis durasi job tidak tercatat. Dibaca 01-12 15:20: 231 dari 232 job worker di `jobs.jsonl` host
  punya `durationMs` (`cli/sidekick:310`, `360`), jadi R80 tidak butuh field baru.
- Batas 2 job CI di RENCANA bertabrakan dengan kunci satu job per worker (`cli/sidekick:158`, `334`); dari 232 job
  itu paling banyak 1 berjalan bersamaan.
- `caffeinate` tidak disebut menahan tidur karena lid di halaman man-nya, dan TRD §7 sudah mencatat tutup layar =
  tidur kecuali `pmset disablesleep 1` (sudo). R77 belum tentu bisa dipenuhi tanpa sudo (T-25).
- Dengan FileVault, sebelum sandi diketik hanya login ssh bersandi yang diterima (man `apple_ssh_and_filevault`),
  sehingga dari host worker tampak ssh ditolak, bukan mati. Dibaca, belum diuji (T-26; diuji 02-12, lihat di bawah).
- `softwareupdate` di Apple silicon punya pilihan untuk masuk sebagai owner dengan sandi (`softwareupdate --help`:
  `--user`, `--stdinpass`); apakah sandi itu selalu diminta belum diuji. Restart sesudah pemasangan berhenti di
  layar FileVault (Q33).
- Sesudah K20, dibaca 01-12 16:57 dari `jobs.jsonl` host: 242 dari 262 job worker masuk lewat `claim`, bukan `run`
  (bacaan 17:37: 247 dari 250 job `claim` di worker berlabel CI).
  `claim` tidak pernah jatuh ke host: saat worker penuh ia keluar 1 seketika (`cli/sidekick:334`) dan pemanggilnya,
  yang ada di luar repo, memutuskan sendiri. Antre yang hanya berlaku untuk `run` tidak menyentuh job CI (Q44).
- T-33 (01-12, sesudah K20): pemanggil itu dibaca. Ia supervisor runner CI: saat `claim` keluar 1 ia menjalankan
  job CI di host, ia memotong `claim` sesudah 60 dtk, dan ia memproses satu job CI sekali jalan. `claim` yang antre
  tidak menambah job CI di worker, hanya menundanya (TRD §15.3). Jawaban Q44 mengikuti temuan ini (K21).
- Sesudah K22, dibaca 01-12 23:50: baris `all-busy` hanya ditulis `run` (`cli/sidekick:209`, `285`), dan `claim`
  yang ditolak tidak menulis apa pun (`cli/sidekick:334`). Di log tidak ada job berlabel CI yang tercatat jalan di
  host, jadi tidak terbedakan antara job CI tidak pernah jatuh ke host dan jatuh tanpa tercatat. Sumber angka untuk
  ambang 10% di K22 diputuskan lewat K24: `state/claim-busy.log` (U75); pengukurannya tetap TERBUKA (TRD T-34).
- Beban 19–27 pada 10 inti (§30.1) tercatat saat kunci hanya mengizinkan satu job per worker
  (`cli/sidekick:158`). Dengan dua job bersamaan, beban, memori, dan suhu worker belum pernah diukur (TRD T-32).
- PRD §5 menaruh antrean di luar lingkup dan menetapkan semua worker sibuk → job jalan di host. README
  menuliskannya (`README.md:6`–`8`), AC7 serta AC8 mengujinya (`cli/tests/cli.sh:85`, `161`). K20 mengubah janji
  itu; yang tersisa hanya semua worker mati → host.
- Sesudah uji 02-12 (rincian TRD §15.3, butir uji): di kedua Mac pemilik Claude Code sehari-hari masuk lewat
  `apiKeyHelper` ke proksi lokal, bukan OAuth. Butir Keychain dan `.credentials.json` yang ada adalah sisa login
  lama dan dijawab 401. Jadi adaptor `claude` (R66) tidak punya token yang hidup di mesin pemilik. Satu GET sukses
  baru didapat sesudah pemilik login OAuth di folder config terpisah (T-24 selesai). Token login itu kedaluwarsa
  ±8 jam kemudian dan tidak diperbarui tanpa memakai CLI-nya; pemilik memilih kuota Claude tidak ditampilkan di
  mesinnya (Q45, K26).
- T-25 dijalankan 02-12 dan terganggu: worker sudah `disablesleep` 1, dipasang sebelumnya di luar Sidekick, jadi
  efek `caffeinate -s` sendiri belum terbukti. Yang terlihat: dengan `disablesleep` 1 worker tetap menjawab 10 menit
  dengan lid tertutup dan memakai baterai. Setelan itu bertahan sesudah restart (T-26) dan tidak tampil di mana pun
  di Sidekick; itu yang ditanyakan pemilik di K25.
- T-26 dijalankan 02-12: teks galat ssh worker yang tertahan sama persis dengan kunci ssh yang salah. Yang
  membedakan hanya riwayat: worker tadinya menyala dengan kunci yang sama. Itu aturan U64, jadi U64 tetap; batasnya
  di TRD §15.6.
- Sesudah K27 (03-12, bawaan tidur worker mati): commit yang membangun bawaan itu (`72e3c5a`) belum ada di `main`
  saat revisi K27 ditulis, jadi rilis harus memuatnya; dan app tidak membedakan sengaja mati dari belum disetel,
  yang baru berakibat kalau bawaan itu kelak dinyalakan (TRD §15.6, §15.7 butir 16).

## 36. Pertanyaan terbuka v1.3
Q27, Q28, Q29, Q30, dan Q32 dijawab pemilik 01-12 (K20, §34), Q43 dan Q44 lewat K21, Q31, Q33–Q35, dan Q37–Q41
lewat K23 (bagian Q37 diganti K25), Q45 lewat K26; Q42 gugur. Cara rilis v1.3 diputuskan lewat K27 (§34; tanpa
nomor Q). Barisnya dibiarkan supaya nomornya tidak dipakai
ulang. Yang masih TERBUKA: bagian Q36 yang ditambahkan K25 (DBD D-36, desainer).
| ID | Hal | Bawaan aman sampai dijawab | Pemutus |
|---|---|---|---|
| Q27 | Endpoint kuota Claude dan Codex tidak resmi dan bisa berubah atau ditutup. Terima risiko itu? | DIJAWAB (K20): diterima. Fitur menyala; sumber yang gagal tampil gagal tanpa mengganggu lainnya (R71) | pemilik |
| Q28 | Ambang notifikasi kuota | DIJAWAB (K20): sisa di bawah 10% per jendela (R88) | pemilik |
| Q29 | Kuota ikut ke Telegram (kejadian atau ringkasan harian)? | DIJAWAB (K20, tafsiran penyusun atas kata telegram di jawaban Q28): ya, sebagai kejadian; ringkasan harian tidak berubah | pemilik |
| Q30 | Sumber 9router (R68) dibangun dengan sandi dashboard di Keychain Sidekick? | DIJAWAB (K20): tidak dibangun. U50 gugur; akun yang hanya ada di 9router tidak tampil | pemilik |
| Q31 | Sumber `openrouter` masuk v1.3? | DIJAWAB (K23): U49 diterima. Dibangun di v1.3, mati sampai pengguna menyimpan kunci | pemilik |
| Q32 | `maxJobs`: berapa, dan job berlebih antre atau jatuh ke host? | DIJAWAB (K20): 2, antre (R78, R85). Yang tidak disebut jawaban itu: Q43, Q44 (dijawab K21) | pemilik |
| Q33 | Tombol pasang update: sampai mana? Memasang bisa meminta sandi owner, dan restart berhenti di FileVault | DIJAWAB (K23): U55 diterima. Tombol hanya menampilkan daftar update dan membuka Pengaturan Sistem di worker; Sidekick tidak memasang dan tidak me-restart | pemilik |
| Q34 | Ambang kesehatan worker | DIJAWAB (K23): U56 diterima. Disk < `clean.thresholdGB`; tekanan suhu Heavy ke atas; baterai < 20% dan tidak dicolok; update otomatis menyala; restart sejak siklus lalu. Tanpa pembaca suhu, tingkat Heavy tidak terbaca; padanannya U76 (BSD §9.4), disetujui lewat K24 | pemilik |
| Q35 | Cara app worker ikut diperbarui | DIJAWAB (K23): U57 diterima. Host hanya memberi tahu versi berbeda; tombol di host menyalin bundel yang terpasang ke worker saat diam, atas klik pemilik. Tidak ada yang otomatis | pemilik |
| Q36 | Arah visual kuota dan kesehatan worker (DBD §14) | DIJAWAB (02-12): desainer menjawab D-20 sampai D-35 (DBD §14); dua pilihan selera disetujui pemilik (K24); sisa D-30, D-31, dan empat butir yang tidak ditanyakan penyusun dijawab lewat tambahan brief pada hari yang sama. Review desainer atas build jalan 03-12 (DBD §14). TERBUKA: D-36 (tidur worker, K25) dan bagian build yang belum dinilai desainer | desainer |
| Q37 | Lid tertutup: kalau T-25 menunjukkan tanpa sudo tidak bisa, pakai aturan sudo kedua atau cukup peringatan? | DIJAWAB (K23): cukup peringatan. Kartu menulis worker akan tidur bila lid ditutup; tidak ada aturan sudo kedua. DIGANTI sebagian (K25, 02-12): aturan sudo kedua ada (R91) dan dipasang atas klik pemilik; tanpa aturan itu jawaban K23 tetap berlaku | pemilik |
| Q38 | Kuota tampil di ikon menu bar (persen terkecil)? | DIJAWAB (K23): tidak; R16 tidak berubah | pemilik, desainer |
| Q39 | Waktu host yang dihemat (K19 butir 4) dihitung bagaimana? PRD §13 dulu menaruh angka itu di luar lingkup karena tidak bisa diukur langsung | DIJAWAB (K23): U58 diterima. Yang tampil = jumlah durasi job yang jalan di worker, dengan nama yang mengatakan itu; kata dihemat tidak dipakai | pemilik |
| Q40 | Login Claude Code biasanya ada di Keychain, dan membacanya bisa memunculkan dialog izin macOS. Siapa yang memicu dialog itu? | DIJAWAB (K23): U67 diterima. Hanya pengguna, lewat satu tombol atau `quota --keychain`; proses latar dan ssh tidak pernah memicunya; berkas `.credentials.json` dibaca otomatis. Perilaku dialognya belum diuji (TRD T-27) | pemilik |
| Q41 | Kuota di halaman web saat `web.login` mati? | DIJAWAB (K23): U53 diterima. Tidak tampil; salinan publik `board.json` tanpa `quota` dan tanpa kesehatan worker | pemilik |
| Q42 | Rilis publik v1.3 dengan kuota boleh jalan sebelum Q27 dijawab? | GUGUR (K20): Q27 sudah dijawab, U69 gugur; rilis mengikuti Wewenang §34 | pemilik |
| Q43 | Batas tunggu antrean: berapa lama, dan sesudah itu job tidak dijalankan atau jalan di host? Juga: kalau worker yang ditunggu mati selagi antre, job jatuh ke host atau tetap menunggu? Jawaban K20 tidak menyebutnya. Data 01-12 16:57: dari 262 job worker, median 118 dtk, 8 lebih dari 10 menit, terlama 41 menit | DIJAWAB (K21): U72 diterima. `queue.waitMinutes` 60, di atas job terlama yang pernah tercatat; sesudah itu job tidak dijalankan, tercatat `expired`, satu pesan Telegram, tidak jatuh ke host. Worker mati selagi antre: `run` jalan di host. Akibatnya beberapa `run` yang antre bisa jatuh ke host bersamaan (TRD §15.6) | pemilik |
| Q44 | `claim` (job CI) ikut antre secara bawaan? Sekarang `claim` keluar 1 seketika saat worker penuh, dan itu kontrak yang sudah dirilis (BSD §6.6). Skrip pemanggilnya ada di luar repo | DIJAWAB (K21): tidak. `claim` keluar 1 seketika saat penuh, seperti v1.0; `claim --wait` pilihan; antre berlaku untuk `run`. Usulan semula (U73: ya) diganti sesudah skrip itu dibaca (TRD T-33): pemanggilnya memotong `claim` sesudah 60 dtk dan menjalankan job CI di host sendiri | pemilik |
| Q45 | Sumber `claude` di mesin pemilik. Uji 02-12: di kedua Mac Claude Code sehari-hari masuk lewat `apiKeyHelper` ke proksi lokal, bukan OAuth; butir Keychain dan `.credentials.json` yang ada sisa login lama (401). Adaptor `claude` (R66) hanya membaca login OAuth, jadi di mesin pemilik ia tidak punya sumber. Pilihan, belum diputuskan: (a) diterima: kuota Claude tidak tampil di mesin pemilik; (b) pemilik memelihara satu login OAuth di folder config terpisah khusus untuk dibaca, dan Sidekick diberi tahu tempatnya (kunci config baru) atau mencari butir Keychain yang namanya berakhiran hash folder itu (TRD T-24); (c) cara lain dari pemilik. Yang perlu diketahui untuk (b): itu login tambahan (K18 menyebut tanpa login baru); Sidekick tidak me-refresh (R73), jadi sesudah token itu kedaluwarsa sumbernya kembali perlu login sampai CLI dijalankan lagi di folder itu; masa berlakunya belum diukur | DIJAWAB (K26): (a). Kuota Claude tidak ditampilkan di mesin pemilik; sumber `claude` dimatikan di config kedua Mac lewat `quota.exclude[]`. Adaptor `claude` dan kunci `quota.claudeConfigDir` tetap ada untuk pengguna yang masuk lewat OAuth. Diukur sesudah pertanyaan ini ditulis: token akses login terpisah itu kedaluwarsa ±8 jam sesudah login (TRD T-24) | pemilik |

Butir uji teknis (pemutus maintainer), TRD §15.3: T-33 selesai 01-12; T-24 dan T-26 selesai 02-12; T-27, T-29,
T-30, dan T-31 sebagian (02-12); T-25 terganggu dan diulang; T-28, T-32, T-34, dan T-35 belum. Syarat rilis yang
dulu tertulis di sini (bagian tidur worker tidak dirilis sebelum T-35 butir (a) dan (b) lulus) diganti K27: v1.3
dirilis dengan tidur worker mati secara bawaan, dan T-35 menjadi syarat sebelum bawaan itu dinyalakan.
Keadaan sesudah 03-12 dan 04-12 (T-32 selesai, T-35 sebagian, T-34 berjalan, bawaan menyala lagi): §37.

## 37. Susulan rilis 1.3.1 dan 1.3.2 (03-12 dan 04-12)
Ditulis 04-12 dari kode pada `d12986d` (rilis v1.3.2), catatan rilis, dan catatan uji di luar repo. v1.3.0 bertag
03-12 pada `e43caa5` dan memuat `72e3c5a`. Teks §30–§36 tidak dihapus; yang diganti disebut di sini.

Keputusan pemilik 03-12 untuk 1.3.1, tanpa nomor K. Menurut catatan build di luar repo jawabannya "gas ikut saranmu"
atas tiga usulan; lembar aslinya tidak dilihat penyusun. Isi usulan, bukan kata pemilik:
- Panel About di app host dan worker (R92).
- Tidur worker kembali menyala secara bawaan. Ini MENGGANTI bagian bawaan K27. Dasarnya T-35 yang dijalankan 03-12
  di satu worker: bentuk baris `SleepDisabled`, aturan sudo, saklar, dan keluar biasa dari app lulus; yang belum
  dijalankan ada di TRD §15.8. Tanpa aturan R91 tetap tidak ada sudo dan hanya ada peringatan.
- App selalu menulis pilihan pengguna untuk setelan itu, menyala atau mati; config tanpa kunci = bawaan.

| ID | Kebutuhan | Prioritas |
|---|---|---|
| R92 | Panel About (1.3.1): versi, nomor build, kredit, dan hak cipta; dibuka dari menu bar dan dari menu app, di host dan worker. Isi kredit mengikuti README | sebaiknya |

Yang berubah dari §30–§36:
- G19, R89, AC61, dan K27: bawaan `worker.disableSleep` sekarang menyala. Worker yang config-nya tanpa kunci itu dan
  aturannya sudah terpasang mulai menahan tidur sesudah diperbarui ke 1.3.1.
- Batasan sengaja mati tidak terbedakan dari belum disetel (K27, §35) gugur: pilihan mati kini tertulis `false`.
- R90 dan AC62, sejak 1.3.2: butir `sleepDisabled` tidak masuk `warn[]` selama Sidekick sendiri yang memegangnya
  (`sleepAuto` true). K25 menulis butir itu ada selama aktif. Sel Terjaga di kartu worker tetap menulis tidur
  dimatikan oleh Sidekick; yang hilang baris peringatan dan hitungannya. Selisih dengan kata K25 ini pilihan
  maintainer dan belum ditinjau pemilik.
- R81, sejak 1.3.2: `app push` menunggu proses app lama keluar, baru membuka app, lalu menunggu proses baru.
  Teruji di worker 04-12 (TRD §15.8).
- R78: dua job bersamaan diukur 03-12 (T-32). Uji itu menemukan dua `run` dari folder yang sama berbagi satu folder
  kerja di worker, sehingga hasil job kedua tidak kembali ke host. Sejak 1.3.1 tiap slot punya folder kerja sendiri.
  Uji ulang lulus, dan `maxJobs` 2 menjadi keadaan akhir di mesin pemilik (K20).
- R36: `sidekick usage` tanpa `--json` mencetak tabel (1.3.2); `--json` tidak berubah.
- Butir uji: T-32 selesai. T-35 sebagian: yang dijalankan lulus; belum dijalankan antara lain pengaman baterai, app
  yang mati tanpa kait keluar, lid tertutup dengan nilai 0, dan job yang sedang jalan saat tidur dilepas (TRD
  §15.8). T-34 berjalan sejak 03-12 23:43.

## 38. v1.3.3 (04-12): pembaruan app dan worker yang selaras
### 38.1 Masalah
Temuan penyusun: app tidak punya pemeriksa pembaruan (TRD §15.2 butir 15). Dalam dua hari terbit tiga rilis (1.3.0,
1.3.1, 1.3.2), semuanya dipasang dengan tangan di host lalu disalin ke worker dengan `app push` atas klik (R81).
Pengguna lain tidak punya cara mengetahui ada rilis baru selain membuka halaman rilis.

### 38.2 Tujuan terukur
| ID | Tujuan | Ukuran |
|---|---|---|
| G20 | Rilis baru sampai ke semua mesin tanpa unduh dan salin dengan tangan (K28) | rilis terbit → tawaran tampil di app paling lama 24 jam kemudian; satu klik atau satu perintah → host berjalan dengan versi baru; tiap worker yang menyala dan kosong berversi sama paling lama dua pembacaan kesehatan (10 menit) sesudahnya; unduhan yang sha256-nya tidak cocok tidak pernah terpasang |

### 38.3 Kebutuhan (lanjutan §31 dan §37)
| ID | Kebutuhan | Prioritas |
|---|---|---|
| R93 | Periksa pembaruan: butir menu di app, dan pengecekan otomatis paling sering sekali sehari, ke rilis terbaru repo publik proyek (API `releases/latest`, tanpa token) | wajib |
| R94 | Ada versi lebih baru → tawaran pasang dengan catatan rilis singkat. Tidak ada yang terpasang tanpa klik di app atau perintah di CLI | wajib |
| R95 | Pengecekan otomatis bisa dimatikan di Pengaturan; butir menu tetap bekerja | wajib |
| R96 | Pasang: unduh zip rilis dan `SHA256SUMS`, cocokkan sha256. Tidak cocok atau gagal → batal, app lama utuh | wajib |
| R97 | Bundel di `/Applications/Sidekick.app` diganti, bundel lama disimpan sebagai `Sidekick.app.old`, app dibuka ulang dengan pola PID `app push` 1.3.2. K29: tukar satu langkah, dan dua pemindahan kalau itu tidak tersedia di mesin itu (Q55); mesin yang sedang menjalankan job `run` menunggu sampai job habis (Q52) | wajib |
| R98 | Tanpa sudo selama `/Applications/Sidekick.app` milik pengguna. Tidak bisa ditulis → tidak ada yang diubah, pengguna diarahkan mengunduh sendiri | wajib |
| R99 | Selaraskan worker: di host, sesudah host terbarui, tiap worker yang menyala dan kosong mendapat `app push` otomatis (klaim eksklusif yang ada). Worker sibuk → ditunda sampai kosong, dan penundaan itu tampil di kartu worker. K29 (Q50): berlaku tiap kali app worker lebih tua dari host, juga sesudah host dipasang dengan tangan; worker tidak pernah diturunkan; bisa dimatikan di config host | wajib |
| R100 | App worker boleh memeriksa sendiri; yang menyelaraskan versi tetap host. K29 (Q54): app worker hanya memberi tahu; `sidekick update` di Terminal worker tetap memasang | sebaiknya |
| R101 | CLI: `sidekick update --check [--json]` (versi sekarang dan terbaru; keluar 0 = terbaru, 10 = ada pembaruan) dan `sidekick update` (pasang ke app di `/Applications`, lalu `app push` ke worker kosong). K29 (Q52): `sidekick update --force` tidak menunggu job | wajib |
| R102 | CLI yang jalan dari repo git (symlink pengembang) menolak `update` dan menyarankan `git pull` | wajib |
| R103 | Keamanan unduhan: hanya HTTPS ke host yang dipatok; sha256 wajib; tidak ada skrip dari unduhan yang dijalankan; karantina dihapus hanya sesudah sha cocok. K29 (Q46): host yang dipatok = `api.github.com`, `github.com`, `release-assets.githubusercontent.com`, `objects.githubusercontent.com`; pengalihan hanya diikuti ke daftar itu | wajib |
| R104 | Telegram: satu pesan saat versi baru terpasang di semua mesin. K29 (Q49): semua mesin = host dan worker yang sedang menyala; worker yang tertinggal disebut di pesan itu | wajib |
| R105 | Tautan lihat semua rilis menuju landing page publik proyek. Halaman itu tidak dipakai sebagai sumber data pembaruan | sebaiknya |

### 38.4 Lingkup
- Masuk: R93–R105 di host dan worker.
- Perubahan lingkup atas K28 (temuan penyusun, bukan dicoret diam-diam):
  - K23 butir Q35 dan R81 menulis tidak ada yang otomatis untuk app worker. R99 mengganti bagian itu: sesudah host
    terbarui, `app push` jalan tanpa klik. Tombol Perbarui app di kartu worker tetap ada.
  - Ini pertama kalinya Sidekick menghubungi internet atas kemauannya sendiri untuk dirinya sendiri: sekali sehari
    ke GitHub, tanpa token dan tanpa data pengguna. GitHub melihat alamat IP dan waktu permintaan itu.
  - Sidekick sekarang menulis ke `/Applications` di host. Sampai 1.3.2 ia hanya menulis ke sana di worker (`app push`).
- Di luar: pasang otomatis tanpa klik atau perintah; menurunkan versi; prarilis dan kanal beta untuk pengguna
  (prarilis hanya dipakai maintainer untuk uji, K29 Q48); pembaruan delta;
  notarisasi dan tanda tangan Developer ID; memperbarui lewat dmg; memperbarui CLI yang dipasang dari repo; memakai
  landing page sebagai sumber data; pemeriksaan tanda tangan rilis di luar sha256 (Q51, K29).
- TERBUKA: DBD D-37 (desainer). Q46–Q55 dijawab pemilik lewat K29 (§38.6).

### 38.5 Kriteria penerimaan
Semua dengan GitHub tiruan (tiruan `curl` yang ada, diperluas; IPD), kecuali disebut lain.
- AC64 (R93, R101): rilis tiruan lebih baru → `update --check --json` memuat versi sekarang, versi terbaru, dan
  `available` true, keluar 10; sama atau lebih tua → `available` false, keluar 0; `1.3.10` terbaca lebih baru dari
  `1.3.9`. Dua pengecekan otomatis dalam 24 jam → tiruan menerima satu permintaan. API gagal, lambat, atau menjawab
  bentuk lain → keluar 1 dengan sebabnya, dan nilai terakhir tetap tersimpan dengan jamnya.
- AC65 (R95): `update.auto` `false` → nol permintaan dari `watch` dan dari pembacaan berkala app; `update --check`
  dengan tangan tetap mengirim satu.
- AC66 (R96, R103): zip yang sha256-nya tidak cocok, `SHA256SUMS` tanpa baris zip itu, atau unduhan terpotong →
  keluar 1, sha256 bundel terpasang sama sebelum dan sesudah, tidak ada `Sidekick.app.new` atau berkas sementara
  yang tertinggal. Dalam catatan tiruan tidak ada alamat selain `https://` ke host di daftar izin; pengalihan ke
  host lain → batal.
- AC67 (R97): sha cocok → bundel berganti, `Sidekick.app.old` berisi versi sebelumnya, versi di bundel = versi
  rilis, dan app dibuka ulang hanya sesudah PID lama hilang. Tidak ada berkas dari dalam unduhan yang dijalankan
  sebelum penggantian selesai (dicek dari catatan tiruan).
  K29 (Q55): tukar satu langkah yang dibuat gagal → dua pemindahan dengan hasil yang sama; pemindahan kedua gagal →
  `Sidekick.app.old` dikembalikan, keluar 1, bundel lama utuh.
- AC68 (R98): folder tujuan tiruan tidak bisa ditulis → keluar 4, tidak ada unduhan, teks menyebut alamat unduh
  manual; `sudo` tidak pernah dipanggil.
- AC69 (R99): sesudah host tiruan terbarui, worker tiruan yang menyala, kosong, dan berversi lebih tua menerima
  satu `app push`. Worker yang memegang job atau ditunggu job antre tidak menerimanya dan tercatat tertunda;
  sesudah kosong, pembacaan berikut mengirimnya. Worker berversi sama atau lebih baru tidak pernah disentuh.
  K29 (Q50): bundel host yang diganti dengan tangan memicu hal yang sama; `update.syncWorkers` `false` → nol
  `app push`.
- AC70 (R102): `SELF` berada di dalam pohon kerja git → `update` keluar 4, teksnya menyebut `git pull`, nol
  permintaan unduh; `update --check` tetap bekerja.
- AC71 (R104): host dan semua worker di config berversi sama dengan rilis yang baru dipasang → satu pesan
  Telegram berisi versi dan mesin; siklus berikut nol. Arti semua mesin saat ada worker yang mati: Q49.
  K29: worker yang tidak menyala tidak menahan pesan; ia disebut tertinggal di pesan itu, dan saat ia kembali lalu
  diselaraskan tidak ada pesan kedua.
- AC72 (R94, R105): tampilan tawaran memuat versi sekarang, versi baru, catatan rilis sebagai teks biasa (tidak
  dirender sebagai HTML, tautan di dalamnya tidak dibuka otomatis), tombol pasang, dan tautan semua rilis.
  Aksesibilitas seperti AC50. K29: di peran worker tidak ada tombol pasang dan teksnya menyebut host yang menyalin
  versinya (Q54); di mesin yang CLI di PATH-nya dari repo, tombol pasang ada dengan satu kalimat bahwa CLI itu tidak
  ikut diperbarui (Q47).
- AC73 (dengan tangan, TRD T-36 sampai T-40): host berpindah ke versi baru lewat pembaru, worker ikut, dan jalur
  gagal meninggalkan app lama utuh. K29 (Q48): diuji dengan prarilis 1.3.3 sebelum rilis itu dijadikan terbaru.
- AC74 (R97, R101; K29, Q52): host tiruan dengan satu job `run` berjalan → `update` menunggu dengan teks sebabnya
  dan bundel tidak berubah; job selesai → tukar jalan; `update --force` → tukar tanpa menunggu.

### 38.6 Keputusan pemilik
- K28 (04-12) Atas usulan Check for Updates pemilik menjawab: "oke". Tambahannya: "selaraskan nanti versi sidekick macbook".
  K28 MENGGANTI bagian tidak ada yang otomatis di K23 butir Q35, khusus untuk `app push` sesudah host terbarui (R99).
  Isi usulan yang disetujui, bukan kata pemilik:
  - App: butir menu Check for Updates… / Periksa Pembaruan… dan pengecekan otomatis paling sering sekali sehari ke
    rilis terbaru repo publik (API `releases/latest`, tanpa token). Ada versi lebih baru → tawaran pasang dengan
    catatan rilis singkat. Bisa dimatikan di Pengaturan.
  - Pasang: unduh zip rilis dan `SHA256SUMS`, cocokkan sha256; gagal → batal, app lama utuh. Ganti
    `/Applications/Sidekick.app` atomik dengan `Sidekick.app.old` tersimpan, lalu buka ulang (pola PID `app push`
    1.3.2). Tidak butuh sudo bila bundel itu milik pengguna; tidak bisa ditulis → arahkan unduh manual.
  - Selaraskan worker: di host, sesudah host terbarui, tiap worker yang menyala dan kosong otomatis `app push`
    (klaim eksklusif yang ada); worker sibuk → ditunda sampai kosong dan tampil di kartu worker. Worker boleh
    memeriksa sendiri, tetapi host yang menyelaraskan.
  - CLI: `sidekick update --check [--json]` (keluar 0 terbaru, 10 ada pembaruan) dan `sidekick update`. CLI di
    repo git menolak `update` dan menyarankan `git pull`.
  - Keamanan: hanya HTTPS ke `github.com` dan `objects.githubusercontent.com`, sha256 wajib, tidak menjalankan
    skrip dari unduhan, karantina dihapus hanya sesudah sha cocok; risiko ad-hoc tanpa notarisasi dicatat.
  - Telegram: satu pesan saat versi baru terpasang di semua mesin.
  - Landing page publik (labs.perumnet.id/sidekick, dikerjakan di luar repo ini) menjadi tautan lihat semua
    rilis; tidak dipakai sebagai sumber data pembaruan.

  Catatan penyusun, bukan kata pemilik:
  - Lembar usulan aslinya tidak dilihat penyusun; isi di atas disalin dari pesan tugas.
  - Tambahan pemilik dibaca sebagai butir selaraskan worker. Kata nanti bisa juga berarti urutan: host dulu, worker
    kemudian. Kedua bacaan menghasilkan R99.
  - Daftar host di butir keamanan tidak cukup untuk yang terlihat 04-12 (§38.7 butir 1): Q46.
  - Kata atomik: `mv` saja tidak menukar dua folder dalam satu langkah. Usul penyusun: tukar satu langkah lewat
    panggilan sistem macOS, dicoba 04-12 di folder sementara (TRD §16.2 butir 13, U85). Yang terjadi kalau jalan
    itu tidak tersedia di satu mesin: Q55.
  - 1.3.2 tidak punya pembaru, jadi 1.3.3 sendiri masih dipasang dengan tangan (§38.7 butir 3): Q48.
  - Q46, Q48, dan Q55 di atas dijawab lewat K29.
- K29 (04-12) Pesan pemilik (09:58): "gas semua aku izinkan". Atas Q46 dan Q51, yang ditanyakan terpisah karena
  menyangkut keamanan: "Setuju keduanya (4 alamat GitHub + sha256 saja untuk 1.3.3)".
  Isi yang disetujui, bukan kata pemilik:
  - Pesan pertama diberikan atas laporan bahwa pertanyaan desain dijawab dengan usul di dokumen, kecuali yang
    menyangkut keamanan atau biaya.
  - Q46 = usulnya: daftar izin empat host (R103). Q51 = usulnya: sha256 dari rilis yang sama cukup untuk 1.3.3,
    risikonya diterima, dan tanda tangan rilis dirancang untuk rilis sesudahnya.
  - Q47, Q48, Q49, Q50, Q52, Q53, Q54, dan Q55 = kolom usul penyusun masing-masing di §38.8, apa adanya. Bawaan aman
    di kolom itu tidak lagi dipakai.
  - DBD D-37 tetap terbuka. Kode boleh jalan lebih dulu dengan kata dari AFD §19–§21 dan pola komponen yang sudah
    ada di app; desainer lalu meninjau build (pola review build v1.3, DBD §14). Untuk v1.3.3 ini MENGGANTI urutan
    di Wewenang §34 (layar baru dibangun sesudah brief ada).
  Lewat Q50, K29 MENGGANTI kata sesudah host terbarui di K28: `app push` tanpa klik berlaku tiap kali app worker
  lebih tua dari host, juga sesudah host dipasang dengan tangan.

  Catatan penyusun, bukan kata pemilik:
  - Lembar jawaban aslinya tidak dilihat penyusun; kata dan isi di atas disalin dari pesan tugas.
  - Pesan pertama berjam 09:58. Q54 dan Q55 baru ditulis sesudah 10:29, dan revisi K28 selesai sekitar 11:00. Jadi
    pesan itu izin umum yang mendahului sebagian daftar, bukan jawaban per butir; penetapan per butir disalin dari
    pesan tugas. Jam jawaban atas Q46 dan Q51 tidak diketahui penyusun.
  - Dua jawaban mengubah kata K28: Q50 (di atas) dan Q55 (di mesin tanpa tukar satu langkah, penggantian tidak
    atomik).
  - Yang berubah karena K29: R97, R99–R101, R103, R104, AC67, AC69, AC71–AC74, dan butir bertanda K29 di TRD §16,
    BSD §10, AFD §19–§21, DBD §16, dan IPD.

### 38.7 Temuan penyusun yang mengubah rancangan (04-12; rincian TRD §16.2)
1. Aset rilis diunduh dari host yang tidak disebut K28. Permintaan ke `github.com` dijawab 302 ke
   `release-assets.githubusercontent.com`, dan API-nya ada di `api.github.com`. Dengan daftar K28 apa adanya, tidak
   ada unduhan yang berhasil.
2. `SHA256SUMS` diunduh dari rilis yang sama dengan zip-nya. Mencocokkannya menangkap unduhan rusak atau terpotong.
   Ia tidak menangkap rilis yang diganti oleh pihak yang menguasai akun atau repo: pihak itu mengganti keduanya.
3. Pembaru baru ada mulai 1.3.3. Host berversi 1.3.2 tidak bisa memperbarui dirinya, jadi uji nyata pembaru butuh
   mesin yang sudah menjalankan kode 1.3.3 dan rilis yang lebih baru daripadanya.
4. Di host pemilik CLI di PATH dan LaunchAgent `watch` menunjuk ke berkas CLI di pohon kerja repo ini. Menurut R102
   `sidekick update` menolak di sana. App memakai CLI di dalam bundelnya sendiri, jadi tombol di app tidak ikut
   menolak, dan sesudah itu versi app dan versi CLI yang dipakai `watch` bisa berbeda.
5. Unduhan lewat `curl` tidak diberi tanda karantina di macOS 27.2.1 (hanya `com.apple.provenance`). Butir
   karantina di K28 jadi tidak berbuat apa-apa di jalur ini; ia tetap ditulis sebagai aturan urutan.
6. Antarmuka pemrograman rilis GitHub tanpa token dibatasi 60 permintaan per jam per alamat IP. Sekali sehari per
   mesin jauh di bawah itu, tetapi beberapa mesin di balik satu alamat berbagi jatah dengan alat lain.
7. Landing page: alamatnya menjawab 404 pada percobaan pertama 04-12 dan 200 pada pukul 10:38 hari yang sama. Isinya
   tidak dinilai penyusun.
8. Tombol Periksa update di kartu worker (R75) memeriksa update macOS. Butir menu baru memeriksa update Sidekick.
   Dua nama yang hampir sama untuk dua hal berbeda: DBD D-37.

### 38.8 Pertanyaan terbuka v1.3.3
Q46–Q55 dijawab pemilik 04-12 (K29, §38.6): yang berlaku adalah usul di kolom ketiga. Bawaan aman di kolom itu
dibiarkan sebagai catatan dan tidak lagi dipakai. Barisnya dibiarkan supaya nomornya tidak dipakai ulang. Yang masih
TERBUKA di v1.3.3: DBD D-37 (desainer). Untuk warna kuota (K30): Q56, Q57, dan DBD D-38, di §39.
| ID | Hal | Jawaban; usul penyusun dan bawaan aman sebelum K29 | Pemutus |
|---|---|---|---|
| Q46 | Host yang boleh dihubungi pembaru. K28 menyebut dua; yang terlihat dipakai 04-12 tiga (`api.github.com`, `github.com`, `release-assets.githubusercontent.com`), dan host kedua K28 tidak terlihat dipakai | DIJAWAB (K29): usul ini berlaku. Daftar izin: `api.github.com`, `github.com`, `release-assets.githubusercontent.com`, `objects.githubusercontent.com`; pengalihan hanya diikuti ke daftar itu. Bawaan aman sebelum K29: daftar K28 apa adanya, artinya pasang lewat pembaru belum bisa jalan dan yang bekerja hanya pemberitahuan | pemilik |
| Q47 | Mesin yang CLI-nya dari repo (host pemilik): tombol pasang di app boleh mengganti bundel di `/Applications` walau `watch` dan CLI di PATH tetap dari repo? | DIJAWAB (K29): usul ini berlaku. Ya, dengan satu kalimat peringatan bahwa CLI di PATH tidak ikut diperbarui; penyelarasan worker memakai bundel yang baru dipasang. Bawaan aman sebelum K29: di mesin seperti itu app hanya memberi tahu, tidak memasang | pemilik |
| Q48 | Cara menguji pembaru sebelum pengguna memakainya, karena 1.3.2 belum punya pembaru | DIJAWAB (K29): usul ini berlaku. Rilis 1.3.3 diterbitkan dulu sebagai prarilis (tidak terlihat oleh `releases/latest`); host diberi build berkode 1.3.3 yang bernomor lebih rendah; pembaru diarahkan ke prarilis itu lewat alamat pengganti untuk tes; lulus → rilis dijadikan terbaru. Bawaan aman sebelum K29: 1.3.3 dipasang dengan tangan dan pembaru baru teruji nyata saat 1.3.4 terbit | pemilik |
| Q49 | Arti semua mesin untuk pesan Telegram bila ada worker yang mati atau dibawa pergi | DIJAWAB (K29): usul ini berlaku. Satu pesan saat host dan semua worker yang sedang menyala selaras, dengan worker yang tertinggal disebut di dalamnya; worker itu diselaraskan diam-diam saat kembali. Bawaan aman sebelum K29: pesan hanya dikirim saat semua worker di config selaras, jadi bisa tidak pernah terkirim | pemilik |
| Q50 | Penyelarasan otomatis berlaku kapan: hanya sesudah pembaru memasang, atau tiap kali worker berversi lebih tua dari host (juga sesudah host dipasang dengan tangan), dan bisa dimatikan atau tidak | DIJAWAB (K29): usul ini berlaku. Tiap kali worker lebih tua dari host, tidak pernah menurunkan, dan bisa dimatikan dengan `update.syncWorkers` `false`. Bawaan aman sebelum K29: hanya sesudah pembaru memasang di host | pemilik |
| Q51 | Cukupkah sha256 dari rilis yang sama (§38.7 butir 2), atau rilis ditandatangani dengan kunci yang kunci publiknya tertanam di app | DIJAWAB (K29): usul ini berlaku. Cukup untuk 1.3.3 dan dicatat sebagai risiko yang diterima, seperti Q27; tanda tangan rilis dirancang untuk rilis sesudahnya. Bawaan aman sebelum K29: sama dengan usul, karena K28 menyebut sha256 | pemilik |
| Q52 | Host menjalankan job saat pembaruan diminta: bundel diganti di bawah job yang sedang jalan atau menunggu | DIJAWAB (K29): usul ini berlaku. Menunggu sampai tidak ada job `run` yang berjalan atau antre di host itu, dengan teks sebabnya; `sidekick update --force` melewatinya. Bawaan aman sebelum K29: menolak dengan keluar 4 selama ada job | pemilik |
| Q53 | Pengecekan otomatis menyala secara bawaan untuk pengguna baru? K28 menyebut bisa dimatikan | DIJAWAB (K29): usul ini berlaku. Menyala, dan dokumentasi pengguna menyebut satu permintaan sehari ke GitHub tanpa data pengguna. Bawaan aman sebelum K29: menyala, menurut bacaan atas K28 | pemilik |
| Q54 | Worker yang memeriksa sendiri (R100): sesudah tahu ada versi baru, app worker boleh memasang sendiri, atau hanya memberi tahu? K28 menyebut worker boleh cek dan host yang menyelaraskan | DIJAWAB (K29): usul ini berlaku. Hanya memberi tahu, dengan kalimat bahwa host yang akan menyalin versinya; `sidekick update` di Terminal worker tetap memasang, untuk worker yang host-nya tidak diperbarui. Bawaan aman sebelum K29: di peran worker app hanya memberi tahu dan `sidekick update` (pasang) keluar 4 | pemilik |
| Q55 | Kata atomik di K28. Tukar satu langkah (TRD U85) butuh `/usr/bin/ruby` dan volume yang mendukungnya. Kalau salah satunya tidak ada di satu mesin: pembaru memakai dua pemindahan (sekejap tanpa `Sidekick.app`) atau menolak? | DIJAWAB (K29): usul ini berlaku. Dua pemindahan, dengan `Sidekick.app.old` dikembalikan kalau pemindahan kedua gagal, seperti `app push` di worker sejak v1.3. Bawaan aman sebelum K29: menolak dengan keluar 4 dan teks unduh manual, karena K28 menulis atomik | pemilik |

Butir uji teknis (pemutus maintainer), TRD §16.4: T-36 sebagian (04-12); T-37 sampai T-40 belum. T-37 memakai
prarilis 1.3.3 (K29, Q48); urutannya di IPD.

## 39. v1.3.3 (04-12): warna kuota menurut sisa (K30)
### 39.1 Permintaan dan keputusan pemilik
- K30 (04-12) Permintaan pemilik: "ubah tampilan sedikit untuk quota agent seperti warna hijau, kuning dan merah
  sesuai sisa usage seperti di 9router bisa kan?" Atas usulan di bawah pemilik menjawab: "oke".
  Isi usulan yang disetujui, bukan kata pemilik:
  - Ambang dihitung dari sisa (100 dikurangi persen terpakai), sama dengan dashboard kuota 9router: sisa di atas 70
    hijau; 30 sampai 70 kuning; di bawah 30 merah; sisa 0 merah dengan kata Habis / Used up.
  - Berlaku untuk batang dan angka persen tiap jendela kuota di app (host dan worker) dan di halaman web. Keadaan
    redup (data lama, perlu login, perlu izin) tetap abu.
  - Pesan Telegram hampir habis tetap memakai `quota.lowPct` (bawaan 10) dan tidak berubah; ikon peringatan di app
    tetap mengikuti `quota.lowPct`.
  - Warna: token baru `ok` (hijau) dan `caution` (kuning), terang dan gelap, lolos kontras AA untuk teks kecil di
    latar app; merah memakai token `fail` yang ada. Rupa akhir di tangan desainer (DBD D-38); build boleh jalan
    dengan token usulan maintainer, lalu ditinjau.

  Catatan penyusun, bukan kata pemilik:
  - Lembar jawaban aslinya tidak dilihat penyusun; kata dan isi di atas disalin dari pesan tugas.
  - Pesan tugas menyebut layar Kuota sebagai S19. Di AFD layar itu S15, dan S19 adalah About (1.3.1). Dokumen ini
    memakai S15.
  - Pesan tugas juga menyebut ringkasan. Di build 1.3.2 Ringkasan tidak memuat batang atau angka per jendela: Q56.
  - K30 MENGGANTI bagian warna keputusan desainer D-22 (angka `text`, isi batang `text2`, di bawah ambang `warn`).
    Letak, ukuran, label sisa, dan simbol di D-22 dan D-24 tidak berubah.

### 39.2 Kebutuhan (lanjutan §38.3)
| ID | Kebutuhan | Prioritas |
|---|---|---|
| R106 | Warna kuota: angka persen dan isi batang tiap jendela kuota diwarnai menurut sisanya. Di atas 70 `ok`; 30 sampai 70 `caution`; di bawah 30 `fail`; sisa 0 `fail` dengan kata Habis / Used up. Berlaku di app host, app worker, dan halaman web (AFD S15) | wajib |
| R107 | Yang tidak berubah: sumber yang redup (data lama, perlu login, perlu izin) tetap abu berapa pun sisanya; gagal dibaca, yang hari ini juga redup (DBD D-24), ikut tetap abu (bacaan penyusun). `quota.lowPct` tetap satu-satunya ambang untuk ikon peringatan, teks hampir habis, angka di sidebar, dan pesan Telegram (R88) | wajib |
| R108 | Token `ok` dan `caution`, terang dan gelap, berkontras paling sedikit 4,5:1 terhadap latar tempat angka itu tampil; merah = `fail` yang ada. Warna tidak menjadi satu-satunya pembawa keadaan: angka sisa selalu tertulis | wajib |

### 39.3 Lingkup
- Masuk: R106–R108, di rilis v1.3.3. Tidak ada kunci config, field `board.json`, atau perintah baru (BSD §10.7).
- Di luar: ambang yang bisa diatur; warna untuk saldo kredit (sumber tanpa jendela); warna atau emoji di pesan
  Telegram; kuota di menu bar; meniru warna 9router (yang sama ambangnya, bukan warnanya).
- TERBUKA: Q56 dan Q57 (§39.6); DBD D-38 (desainer).

### 39.4 Kriteria penerimaan
- AC75 (R106): selftest app (dijalankan `app/build.sh`) memuat aturan pita: sisa 100 dan 71 → `ok`; 70 dan 30 →
  `caution`; 29 dan 1 → `fail`; 0 → `fail` dan teks Habis. Warna mengikuti angka yang tampil: sisa 70,4 terbaca 70
  (`caution`) dan 29,5 terbaca 30 (`caution`).
- AC76 (R106): halaman web memakai aturan yang sama. `cli/web/index.html` memuat `--ok` dan `--caution` di blok
  terang dan gelap dengan nilai yang sama dengan `app/Sources/Theme.swift` (cek teks di `cli/tests/cli.sh`).
  Warnanya sendiri dicek dari tangkapan (TRD T-41), karena tes CLI tidak punya mesin JavaScript.
- AC77 (R107): sumber data lama atau gagal dibaca → angka dan batang `text2` di app dan web, berapa pun sisanya.
  Sumber perlu login atau perlu izin tidak punya jendela (BSD §9.2), jadi tidak ada angka atau batang yang
  diwarnai. Dengan `quota.lowPct` 10: sisa 9 → merah dengan ikon peringatan; sisa 19 → merah tanpa
  ikon, tanpa pesan Telegram, dan tidak menambah angka di sidebar. AC60 lulus tanpa diubah.
- AC78 (R108): `ok`, `caution`, dan `fail`, terang dan gelap, masing-masing ≥ 4,5:1 terhadap `surface`, `canvas`,
  dan `raised` (dihitung dengan rumus WCAG 2.x; angkanya di DBD §17). Label VoiceOver tiap jendela tetap menyebut
  persen sisa atau Habis.

### 39.5 Temuan penyusun (04-12; baca kode 1.3.2 dan bundel 9router; rincian TRD §17)
1. Bundel lokal 9router 0.5.123, halaman kuota dashboard: sisa dibulatkan ke bilangan bulat, lalu di atas 70
   hijau, 30 ke atas kuning, selain itu merah. Cocok dengan ambang K30. Baris saldo kredit di sana biru; Sidekick
   tidak mewarnai saldo.
2. Dengan `quota.lowPct` bawaan 10, jendela bersisa 10 sampai 29 menjadi merah tanpa ikon, tanpa teks hampir habis,
   tanpa angka di sidebar, dan tanpa pesan Telegram. Merah dan peringatan sekarang dua hal yang berbeda.
3. `quota.lowPct` boleh 0 sampai 99. Kalau diisi di atas 30, ikon peringatan muncul di samping angka kuning atau
   hijau.
4. Kuning yang lolos 4,5:1 di latar terang menjadi gelap dan dekat dengan `warn` yang sudah ada; `ok` dan `fail`
   hampir sama terangnya, jadi pengguna buta warna merah-hijau membedakannya dari angka dan panjang batang
   (DBD §17).
5. Halaman web 1.3.2 tidak meredupkan sel sumber yang gagal dibaca; sesudah K30 sel itu harus `text2` (TRD U92).
6. K30 menyebut login dan izin sebagai keadaan redup. Sumber dalam dua keadaan itu ditulis CLI tanpa jendela, jadi
   tidak punya angka atau batang. Yang redup dan masih berangka: data lama dan gagal dibaca.

### 39.6 Pertanyaan terbuka K30
Bawaan aman dipakai sampai dijawab; di kedua butir bawaan aman sama dengan usul, jadi kode tidak tertahan.
| ID | Hal | Usul penyusun dan bawaan aman | Pemutus |
|---|---|---|---|
| Q56 | Ringkasan: K30 menyebut ringkasan, tetapi Ringkasan 1.3.2 hanya memuat kalimat perlu dilihat untuk jendela di bawah `quota.lowPct`, tanpa batang dan tanpa angka per jendela | Usul: Ringkasan tidak berubah; kalimat itu tetap `warn` seperti butir lain di daftarnya, karena ia mengikuti `quota.lowPct`. Menambah kuota ke Ringkasan adalah fitur baru, bukan ubah tampilan sedikit. Bawaan aman: sama dengan usul | pemilik |
| Q57 | Halaman web melipat sumber yang baik menjadi satu kalimat (DBD D-21), kecuali milik host. Jendela worker yang merah (sisa di bawah 30) tetapi masih di atas `quota.lowPct` ikut terlipat, jadi merahnya tidak terlihat di HP | Usul: lipatan tidak berubah di 1.3.3, dan desainer menilainya di D-38. Bawaan aman: sama dengan usul. Arah desainer 04-12: diubah (temuan B-5, DBD §19); pesan tugas K31 memasukkannya ke 1.3.5 (R121, §41). Jawaban pemilik atas Q57 sendiri tidak ada di bahan penyusun | pemilik, dengan desainer |

## 40. Susulan rilis 1.3.3 dan 1.3.4 (04-12)
Ditulis 04-12 malam dari kode pada `a4b5500` (rilis v1.3.4), catatan rilis 1.3.4, dan laporan kerja serta catatan
uji di luar repo. Teks §38 dan §39 tidak dihapus; yang berubah disebut di sini.

- v1.3.3 dirilis 04-12 (tag pada `fecfbc1`): terbit dulu sebagai prarilis (Q48), dipasang di host lewat pembaru,
  lalu dijadikan rilis terbaru. Isinya pembaruan app (§38), warna kuota (§39), dan perbaikan empat temuan wajib
  desainer, B-1 sampai B-4 (`4430799`; DBD §19). Ikut di rilis itu: isi bagian Built with di About dan README
  diubah (`cfcae44`; judul commit-nya menyebut atas kata pemilik 04-12, kata itu sendiri tidak dilihat penyusun);
  R92 tidak berubah.
- Yang berubah dari §39 oleh review desainer: `caution` terang menjadi `#876000` (nilai usulan penyusun `#7A5E00`
  terbaca zaitun), ada token baru `cautionFill` untuk isi batang, dan ikon di dalam sel jendela mengikuti warna
  angkanya (DBD §19). R106 sampai R108 tidak berubah.
- v1.3.4 dirilis 04-12 (`a4b5500`, isinya `a7923d0`), di luar run dokumen. Asalnya: worker yang config-nya hanya
  berisi jalur kabel dan LAN dicatat tidak terjangkau begitu dibawa keluar, padahal masih tersambung Tailscale.
  Pencari jalur sudah mencoba `vpn`, tetapi tidak ada yang pernah mengisinya. Dua kebutuhan, sudah dibangun:

| ID | Kebutuhan | Prioritas |
|---|---|---|
| R109 | `sidekick find-vpn <worker> [<ip atau nama>]` (1.3.4): membaca alamat Tailscale worker lewat jalur yang masih hidup, atau menerimanya sebagai argumen kalau semua jalur mati; memakai Host di `~/.ssh/config` yang HostName-nya alamat itu, atau menambah Host `<nama>-vpn` (User dan IdentityFile disalin dari alias LAN; cadangan di `~/.ssh/config.bak-sidekick`); menyimpannya sebagai jalur `vpn` worker | wajib |
| R110 | `doctor` (1.3.4): worker tanpa jalur `vpn`, atau yang alias vpn-nya tidak menjawab, mendapat baris peringatan dengan perbaikan `sidekick find-vpn <nama>`. Baris itu lulus dan tidak mengubah kode keluar; app menampilkannya sebagai Peringatan berwarna `caution` | wajib |

- AC79 (R109), lulus saat rilis menurut laporan kerja: delapan kasus baru di `cli/tests/cli.sh` (salah satunya LAN
  mati → worker `on` lewat `vpn`). Uji nyata dengan kabel dan LAN sungguh mati, memakai salinan config tanpa
  `vpn`: sebelum `off unreachable`, sesudah `find-vpn` → `on vpn`. Belum diuji di mesin nyata: menulis Host baru
  ke `~/.ssh/config` (uji nyata itu memakai Host yang sudah ada; jalur tulis hanya lulus dengan HOME sementara).
- AC80 (R110), lulus saat rilis menurut laporan yang sama: baris `warn` muncul untuk worker tanpa jalur `vpn`,
  `doctor --json` memuat `"warn":true` dengan `fix`, dan `doctor` tetap keluar 0 kalau tidak ada yang gagal.

Bukti uji nyata 04-12 (catatan uji di luar repo; worker dibawa keluar, jalur `vpn`):
- 1.3.3: `releases/latest` tetap menjawab 1.3.2 selama 1.3.3 masih prarilis (dasar Q48 terbukti). Pembaruan host
  dari 1.3.2 lewat pembaru: 9 dtk, tukar satu langkah, app ditutup dan terbuka lagi, bundel lama tersimpan
  (T-37). Belum: jalan dua pemindahan (Q55) di mesin nyata, dan tombol Pasang dari app (yang diuji jalur CLI).
- 1.3.4, 21:50 sampai 22:15: lulus lewat `vpn` untuk `check`, `status`, `health`, `stats`, `tools` (sesudah
  diulang), `files`, `board`, `usage`, `quota`, `clean check`, `run` kecil dengan hasil kembali, `claim` dan
  `release`, antrean, `update --check`, `find-vpn`, web, dan MCP. T-38, bagian worker yang kembali terjangkau:
  `app push` tanpa klik lewat `vpn` pukul 21:37, worker menjadi 1.3.4. Butir T-38 lainnya (worker memegang job,
  worker lebih baru, bundel host diganti dengan tangan) tidak disebut di catatan uji itu.
- Jaringan saat itu: ssh 1,5 sampai 2,5 dtk per perintah; ping Tailscale 95 ms; rsync 10 MB tidak selesai dalam
  120 dtk (di bawah 0,1 MB/s). Catatan uji menyebut sambungannya lewat relay. Satu baris log ping yang dibaca
  penyusun berbentuk jawaban langsung (alamat dan port), bukan bentuk relay; penyusun tidak mengukur ulang.

## 41. v1.3.5 (04-12): worker yang dibawa pergi (K31)
### 41.1 Masalah (dari uji nyata 04-12, §40)
1. Worker di luar, memakai baterai, jalur `vpn`: `disablesleep` tetap 1. Baterai turun dari 55% ke 52% selama
   uji, dan lid tertutup di tas tidak membuatnya tidur.
2. `run` lewat `vpn` lambat tanpa peringatan: 100 MB tidak selesai dalam 200 dtk dan antrean ikut menunggu. Run
   yang diputus meninggalkan folder kerjanya di worker (dihapus dengan tangan).
3. `ssh-test <alias LAN>` dari luar menyarankan menambah Host, padahal Host ada dan yang gagal nama `.local`.
4. `doctor` melapor gagal untuk share yang tidak ter-mount di worker berjalur `vpn`, dengan perbaikan beralamat
   `.local` yang tidak terjangkau dari luar; `run` sendiri jalan tanpa mount.
5. `tools` sekali menulis worker `off unreachable … skipped` beberapa detik sesudah `check` menulis `on vpn`.
6. Kolom PROVIDER di `sidekick usage` jauh lebih lebar daripada isinya.
7. Kalimat kepala Kuota "ditandai di bawah 10%" tidak cocok dengan warna K30, yang merahnya mulai di bawah 30.
8. Enam temuan desainer atas build 1.3.3 ditunda dari rilis itu (B-5 sampai B-10).

### 41.2 Tujuan terukur dan keputusan pemilik
| ID | Tujuan | Ukuran |
|---|---|---|
| G21 | Worker yang dibawa pergi tidak terjaga di tas, dan job lewat `vpn` tidak menggantung | di baterai tanpa job `disablesleep` 0 dalam dua siklus (T-42); job besar lewat `vpn` mulai di host dalam hitungan detik (T-44); nol folder kerja tertinggal sesudah run terputus (T-45; sejak K32 nama di `syncExclude` boleh tersisa, Q61). K33 (v1.3.6, §42): `disablesleep` 0 belum berarti tidur; sesudah job terakhir selesai di baterai dengan lid tertutup worker tidak menjawab lagi dalam dua siklus (T-48). K34: begitu juga sesudah pelepasan lain di baterai dengan lid tertutup, misalnya charger dicabut (T-48 butir (c)) |

- K31 (04-12) Atas dua usulan di bawah pemilik menjawab: "ikuti saran gas".
  Isi usulan yang disetujui, bukan kata pemilik:
  1. Tidur worker (K25, K27): `disablesleep` ditahan hanya saat worker tersambung listrik. Memakai baterai = tidur
     seperti biasa (`disablesleep` 0), kecuali sedang ada job berjalan di worker itu; job selesai di baterai →
     dilepas. Berlaku juga untuk `caffeinate` milik `worker.keepAwake`. Pengaman baterai di bawah 20% tetap. Kartu
     worker dan `health` menunjukkan alasannya (contoh di usulan: `battery`).
  2. `run` lewat jalur `vpn` hanya dikirim ke worker kalau ukuran folder kirim sesudah exclude di bawah 50 MB;
     lebih besar → jalan di host dengan alasan tercatat (contoh di usulan: `vpn-large`) dan pesan satu baris.
     Ambang bisa diatur lewat kunci config usulan penyusun, bawaan 50 MB. Jalur `cable` dan `lan` tidak berubah.
     Run yang terputus di jalur mana pun tidak meninggalkan folder kerja di worker, kecuali yang hasilnya belum
     tertarik (`pull-failed`), yang memang disimpan.

  K31 MENGGANTI bagian R89 "saklar worker menyala → `disablesleep` 1": sekarang hanya saat dicolok, atau selama
  ada job. Yang tetap: setelan dan bawaannya (§37), aturan sudo R91, pengaman R90, dan batas 10 menit.

  Catatan penyusun, bukan kata pemilik:
  - Lembar jawaban aslinya tidak dilihat penyusun; kata dan isi di atas disalin dari pesan tugas.
  - Nilai `battery` sudah dipakai `awake.json` untuk baterai di bawah 20% tanpa charger, dan host mengirim
    Telegram saat membacanya (BSD §9.6). Untuk tidur biasa di baterai dokumen ini memakai nilai baru `on-battery`,
    supaya host 1.3.4 yang membaca worker 1.3.5 tidak mengirim pesan baterai rendah tiap kabel dicabut.
  - Butir 3 sampai 7 di §41.1 tidak membawa keputusan pemilik; isinya usul penyusun. Butir 8: kata dan nilainya
    dari review desainer; pesan tugas memasukkannya ke 1.3.5 dan menyebutnya final.
  - Pesan tugas menomori revisi ini v1.3.5 dan menyebut `a4b5500` sebagai rilis v1.3.4; keduanya cocok dengan tag.
- K32 (05-12) Keputusan maintainer atas izin umum pemilik, bukan jawaban pemilik per butir: Q58 sampai Q65 dijawab
  dengan kolom usulnya masing-masing di §41.7, apa adanya. Bawaan aman di kolom itu tidak lagi dipakai.
  Dasarnya dua kata pemilik yang sudah tercatat: "ikuti saran gas" (K31) dan "gas semua aku izinkan" (K29); yang
  kedua untuk pertanyaan desain, kecuali yang menyangkut keamanan atau biaya.
  Catatan penyusun, bukan kata pemilik:
  - Pemilik tidak menjawab Q58 sampai Q65 satu per satu. Kedua kata itu tercatat sebelum delapan pertanyaan ini
    ditulis: K29 pada 04-12 pagi, K31 atas dua usulan sebelum §41.7 disusun. Apakah pemilik melihat kedelapannya
    sebelum K32 tidak terlihat di bahan penyusun; isi K32 disalin dari pesan tugas.
  - Keamanan dan biaya: pesan tugas menyebut kedelapannya tidak menyangkut keduanya. Penyusun tidak menemukan
    sudo, tujuan jaringan, token, izin, atau layanan berbayar baru di dalamnya (TRD §18.5).
  - Tiga jawaban menyimpang dari kata K31 apa adanya, yang tadinya menjadi bawaan amannya: Q61 (folder kerja tidak
    dihapus seluruhnya, nama di `syncExclude` ditinggal), Q62 (ada batas waktu kirim 120 dtk yang tidak disebut
    K31), dan Q64 (worker lain yang bukan `vpn` dicoba sebelum host). Q63 menghilangkan satu pesan yang ada di
    1.3.4. Q59 menambah teks. Q58, Q60, dan Q65 sama dengan bawaan amannya.
  - Isinya: Q58 `caffeinate -i` selama ada job di baterai; Q59 pesan tak terjangkau ditambah keterangan
    kemungkinan tidur; Q60 `--on` dan `--tag` dengan folder besar lewat `vpn` → host; Q61 nama di `syncExclude`
    ditinggal; Q62 kiriman `vpn` lebih dari 120 dtk → host dengan `vpn-slow`; Q63 share tidak ter-mount di jalur
    `vpn` bukan masalah; Q64 kandidat yang bukan `vpn` dicoba dulu; Q65 hasil ditarik dulu lalu folder dihapus,
    gagal → disimpan seperti `pull-failed`.
  - DBD D-39 tetap terbuka: kode memakai kata kerja AFD §23, lalu desainer meninjau build.
  - Satu hal yang tidak dijawab usul Q62 ditulis sebagai Q66 (§41.7).

### 41.3 Kebutuhan (lanjutan §39.2 dan §40)
| ID | Kebutuhan | Prioritas |
|---|---|---|
| R111 | Tidur worker menurut daya (K31; mengubah R89): `disablesleep` 1 hanya selama saklar worker menyala DAN worker tersambung listrik. Memakai baterai → `disablesleep` 0, kecuali selama ada job berjalan di worker itu; job terakhir selesai di baterai → kembali 0. Syarat R89 lainnya tetap: setelan, aturan R91, app worker jalan, host terdengar dalam 10 menit. K33 (v1.3.6): kembali 0 dengan lid tertutup juga berarti ditidurkan (R122, §42). K34: begitu juga saat charger dicabut dengan lid tertutup | wajib |
| R112 | `worker.keepAwake` mengikuti aturan yang sama (K31): saat tersambung listrik menahan seperti sekarang; di baterai tidak menahan, kecuali selama ada job berjalan di worker itu. Setelan ini memakai `caffeinate` dan tidak mengubah `disablesleep`; apa yang ditahannya saat lid ditutup belum terukur (T-43, Q58). K32 (Q58): caranya satu penahan `caffeinate -i` selama ada job di baterai. K33 (uji 05-12): `caffeinate -s` terukur tidak menahan tidur lid di baterai; `caffeinate -i` saja saat lid ditutup tetap belum terukur (TRD §18.6) | wajib |
| R113 | Pengaman dan alasan (K31; R90 tetap): baterai di bawah 20% tanpa charger tetap melepas `disablesleep` dan mengirim satu Telegram, juga selagi ada job. Kartu worker di host dan `sidekick health` menunjukkan alasan keadaan tidur: ditahan karena dicolok, ditahan karena ada job, tidur biasa karena memakai baterai, dilepas karena baterai rendah. K32 (Q59): worker yang tak terjangkau dan pembacaan terakhirnya memakai baterai tanpa job mendapat keterangan kemungkinan tidur, di pesan dan di app; pesannya tetap satu per kejadian | wajib |
| R114 | `run` lewat jalur `vpn` (K31): dikirim ke worker hanya kalau ukuran folder kirim sesudah `syncExclude` di bawah ambang; selain itu jalan di host dengan alasan tercatat `vpn-large` dan satu baris pesan. Ambang `run.vpnMaxMB`, bawaan 50. Jalur `cable` dan `lan` tidak berubah. K32: berlaku juga dengan `--on` dan `--tag` (Q60); kandidat lain yang bukan `vpn` dicoba dulu, host hanya kalau tidak ada (Q64); kiriman lewat `vpn` yang belum selesai dalam 120 dtk dihentikan dan job jalan di host dengan alasan `vpn-slow` (Q62) | wajib |
| R115 | Folder kerja di worker (K31): `run` yang gagal kirim, diputus, atau terhenti, di jalur mana pun, tidak meninggalkan folder kerjanya di worker. Yang disimpan hanya folder yang hasilnya belum tertarik (`pull-failed`), dengan pesan seperti sekarang. K32: hasil sebagian job yang diputus ditarik dulu, baru folder dibersihkan (Q65); dibersihkan berarti seperti sesudah job sukses, nama di `syncExclude` ditinggal, jadi folder yang hanya berisi nama itu boleh tetap ada (Q61) | wajib |
| R116 | `ssh-test <alias>` dan baris `ssh` di `doctor`: kalau nama tujuan tidak ter-resolve padahal Host untuk alias itu ada, perbaikannya memakai jalur vpn (`sidekick find-vpn <nama>`), bukan menambah Host; menambah Host hanya disarankan kalau Host memang tidak ada | wajib |
| R117 | `doctor` di jalur `vpn`: share yang tidak ter-mount di worker menjadi peringatan, bukan gagal, karena `run` memakai rsync dan bukan mount; perbaikannya tidak memakai alamat `.local`. K32 (Q63): di jalur `vpn` share yang tidak ter-mount juga bukan masalah `ssd`: tanpa pesan, dan app menulis tidak di-mount di jalur vpn | wajib |
| R118 | Satu sumber status jalur: semua perintah membaca keadaan jalur worker dari satu tempat, dan satu kegagalan sesaat di jalur yang baru saja hidup tidak membuat worker dicatat tak terjangkau atau dilewati | wajib |
| R119 | `sidekick usage`: lebar tiap kolom tabel mengikuti isinya | sebaiknya |
| R120 | Kalimat kepala Kuota menjelaskan arti warna (R106) dan bahwa ikon peringatan muncul di bawah `quota.lowPct`; menggantikan "ditandai di bawah n%" | wajib |
| R121 | Enam temuan desainer atas build 1.3.3 yang ditunda, B-5 sampai B-10, dengan kata dan nilai dari review itu (DBD §19) | wajib |

### 41.4 Lingkup
- Masuk: R111 sampai R121, di rilis v1.3.5. Satu kunci config baru (`run.vpnMaxMB`), dua nilai `reason` dan dua
  field baru di `awake.json`, satu field baru di dokumen kesehatan, satu nilai `pick` baru, dan dua berkas state
  baru di host (BSD §11). Tidak ada perintah baru. K32 menambah nilai `pick` kedua, `vpn-slow` (Q62).
- Di luar: setelan untuk tetap menahan tidur di baterai tanpa job; isian `run.vpnMaxMB` di Pengaturan app (kunci
  config saja); teks alasan `pick` di Riwayat (app 1.3.4 tidak membacanya; yang tampil tanda fallback); batas
  ukuran untuk hasil yang ditarik kembali, untuk `app push`, `tools sync`, dan `files sync` lewat `vpn`; memilih
  ambang menurut sambungan langsung atau relay; `claim` (tidak mengirim folder); tanda tangan rilis (Q51: K29
  menulisnya dirancang untuk rilis sesudah 1.3.3; 1.3.4 tidak memuatnya dan K31 tidak menyebutnya).
- DIJAWAB lewat K32 (05-12): Q58 sampai Q65 (§41.7). TERBUKA: Q66 (§41.7); DBD D-39 (kata baru K31 dan K32, desainer). Menurut pola K29 kode boleh jalan dengan
  kata di AFD §23, lalu desainer meninjau build.

### 41.5 Kriteria penerimaan
- AC81 (R111): worker tiruan (tiruan `pmset` dan `sudo` yang ada), setelan otomatis, aturan terpasang, keadaan
  saklar menyala dan segar. Dicolok → `want` 1, `reason` `on`. Baterai 80% tanpa charger dan tanpa job → `want` 0,
  `reason` `on-battery`, dan `disablesleep 0` dipanggil. Baterai 80% dengan satu job di `running.json` yang segar
  → `want` 1, `reason` `job`. Daftar job kosong → 0 lagi. `running.json` berisi job tetapi lebih tua dari 10 menit
  → 0. Mac tanpa baterai → `on`.
- AC82 (R112): worker tiruan dengan `worker.keepAwake` menyala dan tanpa aturan R91. `awake --json` membawa `ac`
  dan `jobs` di semua cabang, juga `no-rule`. Selftest app: dicolok → satu penahan, berbendera `-s`; baterai
  dengan satu job → penahan `-s` dan penahan kedua berbendera `-i`; baterai tanpa job → hanya penahan `-s`, yang
  di baterai tidak berlaku. Pembaca kesehatan tidak berubah. Apa yang terjadi saat lid ditutup: T-43.
- AC83 (R113): baterai 19% tanpa charger dengan satu job di `running.json` → siklus pertama `reason` `battery`
  dengan nilai belum berubah, siklus berikut `disablesleep 0`; AC62 lulus tanpa diubah. `health --json` membawa
  `sleepReason`, dan `sleepAuto` true untuk `on`, `job`, dan `push`. `on-battery` tidak menambah butir `warn[]`
  dan tidak mengirim Telegram.
- AC84 (R114): host tiruan dengan worker di jalur `vpn`, tanpa `run.vpnMaxMB`: folder 49 MB sesudah exclude →
  dikirim; 50 MB → jalan di host, `jobs.jsonl` berisi `pick` `vpn-large` dan `fallback` true, satu baris di
  stderr yang memuat ukuran dan ambang, nol panggilan rsync ke worker, slot dilepas. Folder 60 MB yang 20 MB-nya
  di `node_modules` → dikirim. Jalur `lan` dengan 500 MB → dikirim. `run.vpnMaxMB` 200 → 100 MB dikirim; 0 →
  tanpa batas. Nilai di luar 0 sampai 102400 → `config set` menolak.
  K32: `--on <worker>` dengan 60 MB lewat `vpn` → host dengan pesan yang sama (Q60). Dua worker, yang terpilih
  berjalur `vpn` dan yang lain `lan` dengan slot kosong, 60 MB → dikirim ke worker `lan` tanpa pesan, dan `pick`
  bukan `vpn-large`; worker `lan` itu mati → host, `vpn-large` (Q64).
- AC85 (R115): (a) kirim gagal sesudah sebagian tertulis → folder kerja dihapus di worker dan job jalan di host
  (`sync-failed`); (b) `run` diberi TERM selagi job jalan → proses job di worker dihentikan, hasil sebagian
  ditarik (Q65), folder dihapus, status `interrupted`; (c) worker tak terjangkau saat folder yang tidak punya
  hasil harus dihapus → jalurnya tercatat di host dan dihapus pada kontak berikut; (d) tarik gagal → folder TIDAK
  dihapus, status `pull-failed`, pesan menyebut letaknya; (e) sesudah (a) dan (b) nama di `syncExclude` yang sudah
  ada di folder itu ikut terhapus (kalimat sebelum K32; bawaan aman Q61). K32 (Q61) menggantinya: sesudah (a) dan
  (b) nama itu masih ada, dan selain nama itu folder kosong.
- AC86 (R116): `ssh-test` dengan Host yang ada dan nama tujuan tak ter-resolve → `fix` memuat `find-vpn` dan tidak
  memuat saran menambah Host; alias tanpa Host → `fix` tetap menyarankan menambah Host. Bentuk JSON dan kode
  keluar (0, 1) tidak berubah. Baris `ssh` di `doctor` memakai aturan yang sama.
- AC87 (R117): `doctor` dengan worker di jalur `vpn` dan share tidak ter-mount → baris `mount` berupa `warn`,
  `fix`-nya tidak memuat `.local`, dan `doctor` keluar 0 kalau tidak ada yang gagal; worker yang sama di jalur
  `lan` → tetap gagal dengan perbaikan lama. K32 (Q63): status dengan worker berjalur `vpn` dan `ssd` false →
  `state/watch/problems` tidak memuat `<nama>:ssd` dan tidak ada pesan; worker yang sama di jalur `lan` → kunci dan
  pesan seperti sekarang.
- AC88 (R118): tiruan ssh yang gagal sekali lalu berhasil → `tools`, `check`, dan `status` melaporkan worker `on`
  dan `state/switch/<nama>` tidak pernah berisi `unreachable`; gagal dua kali berturut → `off unreachable`
  seperti sekarang; penolakan kunci tidak diulang. Di mesin nyata: T-46.
- AC89 (R119): `usage` dengan nama provider terpanjang 11 huruf → kolom MODEL mulai paling jauh di kolom 14;
  `--json` tidak berubah.
- AC90 (R120): app EN dan ID memuat kalimat baru (AFD §23); dengan `quota.lowPct` 0 bagian ikon berganti menjadi
  ambang mati; teks lama tidak ada lagi di sumber.
- AC91 (R121): enam butir B-5 sampai B-10 terpenuhi (rincian DBD §19), dicek dari tangkapan (T-47).
- AC92 (R113; K32, Q59): dokumen kesehatan worker tiruan ber-`sleepReason` `on-battery`, lalu worker itu tak
  terjangkau → tepat satu pesan untuk kunci `<nama>:off`, dengan baris kedua kemungkinan tidur (BSD §11.3);
  `sleepReason` `on` → pesan 1.3.4 apa adanya. `state/switch/<nama>` berisi `unreachable` di kedua kasus.
- AC93 (R114; K32, Q62): worker di jalur `vpn`, kiriman di bawah ambang, `timeout` tiruan yang menghentikan
  kiriman → folder kerja dibersihkan, slot dilepas, job jalan di host, `pick` `vpn-slow` dan `fallback` true, satu
  baris di stderr yang memuat 120. Kiriman yang gagal sendiri sebelum batas itu → `sync-failed` seperti sekarang.
  Jalur `lan` → kiriman tidak dibungkus batas waktu.

### 41.6 Temuan penyusun (04-12; baca kode pada `a4b5500`, log uji, dan spike lokal; rincian TRD §18.2)
1. `caffeinate -s` hanya berlaku saat tersambung listrik (halaman manual macOS). Jadi `worker.keepAwake` sudah
   tidak menahan di baterai sebelum K31; yang belum ada hanya bagian selama ada job (R112, Q58).
2. Sesudah K31 lid yang ditutup di baterai berarti worker tidur, jadi worker itu menjadi tak terjangkau dan host
   mengirim pesan tak terjangkau tiap kali (R25). Sebelum K31 hal itu tertutup oleh `disablesleep` 1 (Q59).
3. Antara job tiba dan `disablesleep` 1 terpasang ada jeda paling lama satu siklus app worker (bawaan 30 dtk).
   Lid yang ditutup dalam jeda itu menidurkan worker dan memutus job.
4. Dengan laju terukur di bawah 0,1 MB/s, kiriman 49 MB butuh lebih dari 8 menit. Ambang ukuran saja belum
   menutup tujuan G21 selama sambungannya selambat itu (Q62).
5. Nama di `syncExclude` yang dibuat job di worker sengaja ditinggal sesudah job sukses, supaya dipakai ulang.
   Folder kerja proyek seperti itu tidak pernah benar-benar hilang (Q61).
6. Sebab kolom PROVIDER lebar ditemukan dan diulang dengan teks karangan: baris judul 45 huruf ikut diratakan
   bersama tabel, jadi kolom pertama selebar judul itu.
7. Sebab butir 5 di §41.1 belum terbukti. Dugaan penyusun: batas sambung ssh 3 dtk terlalu dekat dengan ssh lewat
   `vpn` yang terukur sampai 2,5 dtk. Kejadiannya sekali dan tidak diulang penyusun; T-46 mengukurnya dulu.
8. Share yang tidak ter-mount juga menjadi masalah `ssd` di host (Telegram dan tanda di app), dan perbaikan baris
   port di `doctor` juga beralamat `.local`. Yang kedua ikut dibetulkan R117; yang pertama Q63.
9. Host 1.3.4 yang membaca worker 1.3.5 tidak mengenal `reason` `job` dan akan menulis tidur dimatikan di luar
   Sidekick selama job di baterai. Urutan pembaruan biasa (host dulu, K28) menghindarinya.

### 41.7 Pertanyaan terbuka K31
Bawaan aman dipakai sampai dijawab. Kode tidak tertahan. K32 (05-12): Q58 sampai Q65 DIJAWAB dengan kolom usulnya
apa adanya; itu keputusan maintainer atas izin umum pemilik, bukan jawaban pemilik per butir (§41.2). Q66 baru.
| ID | Hal | Usul penyusun dan bawaan aman | Pemutus |
|---|---|---|---|
| Q58 | Cara `worker.keepAwake` menahan selama ada job di baterai; K31 tidak menyebut caranya. Yang terbaca: `caffeinate -s` tidak berlaku di baterai dan `caffeinate -i` menahan tidur menganggur (halaman manual); `run` sudah membungkus jobnya dengan `-i`, job `claim` tidak. Apakah salah satunya menahan tidur karena lid ditutup belum pernah terukur (T-25) | DIJAWAB (K32): usul ini berlaku, dan sama dengan bawaan amannya. Usul dan bawaan aman: penahan `-s` yang ada tidak diubah; selama daftar job tidak kosong dan worker memakai baterai, app worker menambah satu penahan `caffeinate -i`. Kalau T-43 menunjukkan lid tertutup tetap menidurkan worker, itu ditulis di kartu sebagai batasan; menahan lid tertutup di baterai tetap hanya lewat R111 | maintainer atas izin umum pemilik (K32) |
| Q59 | Worker yang tertidur di baterai menjadi tak terjangkau, jadi pesan tak terjangkau terkirim tiap lid ditutup di baterai | DIJAWAB (K32): usul ini berlaku. Usul: alasan saklar tetap `unreachable` dan pesan tetap satu per kejadian, tetapi pesan dan kartu menambah bahwa keadaan terakhirnya memakai baterai tanpa job (kemungkinan tidur). Bawaan aman sebelum K32: pesan 1.3.4 apa adanya | maintainer atas izin umum pemilik (K32) |
| Q60 | `run --on <worker>` atau `--tag` dengan folder besar lewat `vpn`: K31 tidak menyebut pengecualian | DIJAWAB (K32): usul ini berlaku, dan sama dengan bawaan amannya. Usul: sama, jalan di host; pesannya menyebut `run.vpnMaxMB`. Bawaan aman: sama dengan usul | maintainer atas izin umum pemilik (K32) |
| Q61 | Sesudah run terputus, nama di `syncExclude` yang sudah ada di folder kerja (misalnya `node_modules` buatan job sebelumnya): dihapus atau ditinggal | DIJAWAB (K32): usul ini berlaku. Usul: sama dengan sesudah job sukses: kiriman dan hasil dihapus, nama itu ditinggal untuk dipakai ulang, jadi folder yang hanya berisi nama itu tetap ada. Bawaan aman sebelum K32: kata K31 apa adanya, seluruh folder kerja dihapus dan job berikut membuatnya lagi | maintainer atas izin umum pemilik (K32) |
| Q62 | Kiriman kecil lewat `vpn` yang lambat tetap bisa menggantung beberapa menit (temuan 4) | DIJAWAB (K32): usul ini berlaku. Usul: kiriman lewat `vpn` yang belum selesai dalam 120 dtk dihentikan, folder dibersihkan (R115), dan job jalan di host dengan alasan `vpn-slow`. Bawaan aman sebelum K32: tanpa batas waktu, K31 apa adanya. Yang tidak dijawab usul ini: Q66 | maintainer atas izin umum pemilik (K32) |
| Q63 | Share tidak ter-mount di worker berjalur `vpn` juga dilaporkan sebagai masalah `ssd` (dibaca dari kode, belum diamati) | DIJAWAB (K32): usul ini berlaku. Usul: di jalur `vpn` itu bukan masalah: tanpa pesan, dan kartu menulis tidak di-mount di jalur vpn. Bawaan aman sebelum K32: seperti 1.3.4. Bacaan penyusun atas kata kartu: baris SSD bersama di S2 dan S3, karena kartu worker S16 tidak punya sel SSD (TRD U108) | maintainer atas izin umum pemilik (K32) |
| Q64 | Lebih dari satu worker: kandidat terpilih berjalur `vpn` dan foldernya besar, sedangkan kandidat lain berjalur `cable` atau `lan` dan punya slot kosong. K31 hanya menyebut jalan di host | DIJAWAB (K32): usul ini berlaku. Usul: kandidat yang bukan `vpn` dicoba dulu; host hanya kalau tidak ada. Bawaan aman sebelum K32: K31 apa adanya, langsung ke host | maintainer atas izin umum pemilik (K32) |
| Q65 | Job yang diputus selagi jalan sudah menulis hasil sebagian di worker. K31: folder kerjanya tidak ditinggal. Menghapusnya tanpa menarik berarti hasil sebagian itu hilang; hari ini folder itu tertinggal dan bisa diambil dengan tangan | DIJAWAB (K32): usul ini berlaku, dan sama dengan bawaan amannya. Usul dan bawaan aman: sesudah proses job dihentikan, hasil ditarik dulu seperti di akhir job biasa (tidak menimpa berkas host yang lebih baru), baru folder dihapus; tarik gagal atau diputus lagi → folder disimpan dengan pesan, seperti `pull-failed`. Pilihan lain: dihapus tanpa ditarik, keluar lebih cepat dan hasil sebagian hilang | maintainer atas izin umum pemilik (K32) |
| Q66 | Batas waktu kirim 120 dtk (Q62, K32): usul Q62 tidak menyebut apakah batas itu bisa diubah atau dimatikan. Tanpa itu `run.vpnMaxMB` 0 tidak lagi mengembalikan perilaku 1.3.4, dan pada sambungan selambat 04-12 tidak ada cara mengirim job lewat `vpn` yang kirimannya butuh lebih dari 120 dtk | Usul: `run.vpnMaxMB` 0 mematikan keduanya, batas ukuran dan batas waktu; satu kunci, tanpa kunci baru. Bawaan aman: kata usul Q62 apa adanya, batas 120 dtk selalu berlaku di jalur `vpn` | pemilik |

## 42. v1.3.6 (05-12): worker tidur sesudah job di baterai dengan lid tertutup (K33; diperluas K34)
Ditulis 05-12 dari catatan uji di luar repo, pesan tugas, dan kode di pohon kerja (belum di-commit, di atas
`25fa62c`). Teks §41 tidak dihapus; yang berubah disebut di sini. v1.3.5 dibangun dan dirilis 05-12 (tag pada
`25fa62c`), jadi kalimat belum ada kode di baris status §41 tidak lagi berlaku; selisih rancangan §41 dengan build
itu belum ditulis.
K34 (05-12): Q67 dijawab pemilik dan perbaikan K33 diperluas ke setiap pelepasan di baterai dengan lid tertutup
(§42.2). Teks K33 di bawah tidak dihapus, kecuali tanda terbuka Q67 di §42.4; yang berubah bertanda K34. Bagian
K33 (kode dan dokumen) di-commit pada `0ae23ea` di cabang `v136`, belum bertag; perluasan K34 ada di pohon kerja
di atasnya, belum di-commit.

### 42.1 Masalah (dari uji nyata 05-12; rincian TRD §18.2 butir 19 sampai 22 dan §18.4)
1. Worker 1.3.5 di luar, memakai baterai, jalur `vpn`. Lid ditutup selagi job 5 menit jalan: job selesai dan
   hasilnya kembali (yang diminta K31). Sesudah itu `disablesleep` kembali 0 dan alasannya `on-battery`, tetapi
   worker tidak tidur: masih menjawab ssh 20 menit kemudian (09:23) dengan lid tertutup, dan baterai turun dari
   77% ke 75% selama itu. Itu keadaan yang mau dihindari G21: terjaga di dalam tas.
2. Ukuran G21 dan butir (d) T-42 hanya membaca `disablesleep` 0, bukan tidur, jadi keduanya lulus dalam keadaan
   ini.

### 42.2 Keputusan pemilik
- K33 (05-12, antara 09:20 dan 09:30 WITA menurut pesan tugas) Atas usul perbaikan di bawah pemilik menjawab:
  "gas".
  Isi usul yang disetujui, bukan kata pemilik: `awake` di worker, saat alasannya berpindah dari `job` ke
  `on-battery` dan lid tertutup, menulis `awake.json` dulu lalu memanggil `pmset sleepnow` satu kali. Alasannya
  tetap `on-battery`, tanpa nilai baru. Tidak saat tersambung listrik, tidak saat lid terbuka, dan tidak
  berulang.

  K33 MELENGKAPI K31 butir 1 (job selesai di baterai → dilepas): dilepas sekarang juga berarti ditidurkan, kalau
  lid tertutup. Yang tetap: R111 sampai R113, aturan sudo R91, dan pengaman R90.

  Catatan penyusun, bukan kata pemilik:
  - Lembar jawaban aslinya tidak dilihat penyusun; kata dan isi di atas disalin dari pesan tugas. Catatan uji
    memuat izin pemilik untuk percobaan `pmset sleepnow` pukul 09:23, dan baris terakhirnya masih menunggu
    jawaban untuk dokumen dan kode.
  - Kodenya sudah ada di pohon kerja saat dokumen ini ditulis, jadi dokumen ini mencatat yang dibangun, bukan
    merancangnya.
  - Menurut pesan tugas v1.3.6 rilis perbaikan dan fitur dibekukan sejak 05-12. Pembekuan itu tidak tertulis di
    bahan lain yang dibaca penyusun.
  - Sebab yang disebut pesan tugas (lid ditutup saat `disablesleep` 1, dan macOS tidak menilai ulang lid saat
    nilainya kembali 0) adalah bacaan atas satu pengamatan di satu MacBook. Yang terukur gejalanya dan bahwa
    `pmset sleepnow` tanpa sudo menidurkan worker itu, masing-masing sekali.
  - Hasil lain dari uji yang sama, menurut pesan tugas: T-42 lulus seluruhnya; butir (a) dan (b) T-44 lulus (5 MB
    dalam 32 dtk; 49 MB dihentikan di 120 dtk dengan `vpn-slow`, worker bersih); kecurigaan bahwa `caffeinate -s`
    milik `worker.keepAwake` menahan tidur lid di baterai gugur. Yang tidak ada di catatan uji itu: TRD §18.4.
- K34 (05-12, menurut pesan tugas; jamnya tidak disebut) Atas Q67 (§42.7) pemilik menjawab: "sekalian".
  Isi yang berlaku, dari pesan tugas dan bukan kata pemilik: setiap siklus `awake` yang melepas `disablesleep`
  dari 1 ke 0 selagi worker memakai baterai dan lid tertutup menulis `awake.json` dulu lalu memanggil
  `pmset sleepnow` satu kali, apa pun sebabnya: job selesai, charger dicabut, baterai di bawah 20% (pada siklus
  kedua, saat pengaman melepas), host tidak terdengar 10 menit, saklar dimatikan, atau app worker ditutup. Lid
  terbuka atau tersambung listrik: tidak. Tidak berulang, karena hanya pada perpindahan 1 ke 0. Tanpa nilai
  `reason` baru.

  K34 MEMPERLUAS K33: syarat perpindahan alasan `job` ke `on-battery` diganti perpindahan nilai `disablesleep`
  1 ke 0. Yang tetap dari K33: tanpa sudo, sesudah `awake.json` ditulis, tidak saat tersambung listrik, tidak
  saat lid terbuka, tidak berulang.

  Catatan penyusun, bukan kata pemilik:
  - Lembar jawaban aslinya tidak dilihat penyusun; kata dan isi di atas disalin dari pesan tugas. Catatan uji
    05-12 tidak memuat jawaban itu.
  - Kolom usul Q67 meminta T-48 butir (c) diukur dulu. Ukuran itu tidak dijalankan: perluasan dibangun tanpa
    menunggunya, jadi dugaan bahwa worker tetap bangun sesudah charger dicabut dengan lid tertutup masih belum
    terukur (TRD §18.2 butir 22), dan sebab lainnya tidak punya pengamatan sendiri.
  - Kodenya sudah ada di pohon kerja saat revisi ini ditulis, jadi dokumen mencatat yang dibangun.
  - Alasan yang dilaporkan sekarang alasan siklus itu (`on-battery`, `battery`, `stale`, `off`, atau `quit`),
    tidak selalu `on-battery` seperti di K33.

### 42.3 Kebutuhan (lanjutan §41.3)
| ID | Kebutuhan | Prioritas |
|---|---|---|
| R122 | Tidur sesudah job di baterai (K33; melengkapi R111): saat job terakhir selesai di worker yang memakai baterai dan lid-nya tertutup, worker ditidurkan satu kali, tanpa sudo. Tidak saat tersambung listrik, tidak saat lid terbuka, dan tidak diulang di siklus berikutnya. Alasan yang dilaporkan tetap `on-battery`. K34: berlaku untuk setiap pelepasan `disablesleep` dari 1 ke 0 di baterai dengan lid tertutup, bukan hanya sesudah job: juga charger dicabut (R111), pengaman baterai (R90), host tidak terdengar, saklar dimatikan, dan app worker ditutup (R89). Alasan yang dilaporkan alasan siklus itu, tanpa nilai baru | wajib |

### 42.4 Lingkup
- Masuk: R122, di rilis v1.3.6. Satu perintah luar baru di worker (`pmset sleepnow`, tanpa sudo) dan satu bacaan
  baru (`ioreg`, keadaan lid). Tidak ada perintah, kunci config, field, nilai `reason`, teks, atau layar baru;
  app tidak berubah selain nomor versinya.
- Di luar: menidurkan worker pada perpindahan lain dari `disablesleep` 1 ke 0 (Q67); kunci untuk mematikan
  perilaku ini; menidurkan saat tersambung listrik; teks kartu atau pesan khusus untuk worker yang ditidurkan;
  Q66, D-39, dan sisa uji T-43 sampai T-47, yang tetap terbuka seperti di §41.
- K34: butir pertama Di luar pindah ke Masuk (R122). Tidak menambah perintah luar, bacaan, kunci config, field,
  nilai `reason`, teks, atau layar. Yang tetap di luar: menidurkan saat tersambung listrik, dan sisanya di atas.
- Q67 DIJAWAB (K34, §42.7). Tidak ada pertanyaan terbuka lain di bagian ini.

### 42.5 Kriteria penerimaan
- AC94 (R122): worker tiruan seperti AC81, baterai 80% tanpa charger, dengan tiruan `pmset` yang mencatat tiap
  `sleepnow` dan tiruan pembaca lid. (a) job selesai dengan lid terbuka → nol `pmset sleepnow`; (b) alasan `job`,
  lalu daftar job kosong dengan lid tertutup → tepat satu `pmset sleepnow`, dan `reason` `on-battery`; (c) siklus
  `on-battery` berikutnya → tidak bertambah; (d) tersambung listrik dengan lid tertutup, satu job datang dan
  selesai → tidak bertambah. Di mesin nyata: TRD T-48. Urutan tulis `awake.json` sebelum `pmset sleepnow` tidak
  dicek tes (bacaan kode).
  K34 menambah tiga cek, di berkas tes berlabel Q67: (e) dicolok dengan lid tertutup, lalu charger dicabut tanpa
  job → satu `pmset sleepnow` lagi, dan `reason` `on-battery`; (f) job jalan di baterai dengan lid tertutup, lalu
  saklar dimatikan → satu lagi, dan `disablesleep` 0; (g) pelepasan yang sama dengan lid terbuka → tidak
  bertambah. Tidak dicek tes: pelepasan baterai rendah, host tidak terdengar 10 menit, dan app worker ditutup
  (dicoba penyusun dengan tiruan di luar repo, TRD §18.4).

### 42.6 Temuan penyusun (05-12; baca kode pohon kerja dan catatan uji; rincian TRD §18.6)
1. Yang ditutup hanya perpindahan `job` → `on-battery`. Worker berlid tertutup yang kehilangan host selagi job
   jalan (dibawa keluar jangkauan jaringan) tidak lewat perpindahan itu: keadaan saklar dari host menua paling
   lambat bersamaan dengan daftar job dan diperiksa lebih dulu, jadi alasannya `stale`, bukan `on-battery`. Sama
   halnya pelepasan
   baterai rendah (`battery`, R90) dan charger yang dicabut tanpa membuka lid (`on` → `on-battery`). Kalau sebab
   di §42.2 benar, di ketiganya `disablesleep` menjadi 0 tetapi worker tetap bangun; untuk R90 itu berarti
   pengamannya melepas tanpa menidurkan. Bacaan kode; tidak satu pun diuji (Q67, T-48 butir (c)).
2. Worker yang ditidurkan menjadi tak terjangkau, jadi host mengirim satu pesan (R25) tiap job terakhir yang
   selesai di baterai dengan lid tertutup. Keterangan kemungkinan tidur (K32, Q59) hanya ikut kalau pembacaan
   kesehatan terakhir sudah melihat `on-battery`.
3. Deretan job berurutan terpotong: kalau jeda antara dua job tertangkap satu siklus worker, worker ditidurkan dan
   job berikutnya jatuh ke worker lain atau host.
4. Pengamatan itu dari satu mesin dan satu kali, dan `pmset sleepnow` dicoba lewat ssh, bukan dari app worker.
   Jalur utuhnya di mesin nyata belum diuji (T-48).
5. Worker 1.3.5 tetap berperilaku §42.1 sampai diselaraskan (R99). Tidak ada syarat urutan pembaruan: host 1.3.5
   membaca worker 1.3.6 tanpa perbedaan.

K34 (05-12; baca kode pohon kerja dan percobaan dengan tiruan di luar repo; rincian TRD §18.3 U109 dan §18.6):
6. Butir 1 tertutup: ketiga jalan itu, saklar yang dimatikan, dan app worker yang ditutup sekarang ikut
   ditidurkan. Dua punya cek di tes (charger dicabut, saklar dimatikan); baterai rendah, host tidak terdengar,
   dan `awake off` dijalankan sekali dengan tiruan di luar repo. Tidak satu pun diuji di mesin nyata.
7. Butir 2 melebar: pesan tak terjangkau sekarang juga menyusul charger yang dicabut, pelepasan baterai rendah,
   dan app worker yang ditutup. Host tidak terdengar tidak menambah pesan (worker itu sudah tak terjangkau, atau
   host tidak jalan), dan saklar yang dimatikan tidak diberitakan. Bacaan kode.
8. Job yang masih jalan di worker itu terputus saat worker ditidurkan karena baterai rendah, host tidak
   terdengar (menurut TRD U77: host mati, `watch` dan app host tidak jalan, atau worker keluar jangkauan), atau
   saklar dimatikan. TRD §15.6 sudah menulis begitu untuk saklar dan pengaman baterai; kalau sebab di §42.2
   benar, sampai 1.3.5 worker itu tetap bangun dan jobnya jalan terus.
9. Nilai `disablesleep` 1 yang dipasang di luar Sidekick ikut kena: dengan setelan otomatis dan aturan terpasang,
   `awake` mengembalikannya ke 0 di baterai tanpa job (sejak K31), dan sekarang juga menidurkan worker kalau lid
   tertutup.
10. Worker tanpa `/usr/bin/jq` (macOS 14): pengaman baterai tidak pernah melepas, karena pelepasan siklus kedua
    membaca alasan sebelumnya dengan `jq`. Bukan akibat K34: baris pembacanya ada sejak build 02-12. Jalur baterai
    rendah K34 tidak pernah tercapai di sana. Dicoba dengan `jq` tiruan yang gagal, tidak di macOS 14.
11. Pelepasan saat tersambung listrik dengan lid tertutup (saklar dimatikan, host tidak terdengar) tidak
    ditidurkan: di luar K34.

### 42.7 Pertanyaan terbuka K33
Bawaan aman dipakai sampai dijawab. Kode tidak tertahan. K34 (05-12): Q67 DIJAWAB pemilik; yang dibangun isi
usulnya, bukan bawaan amannya, dan tanpa syarat ukur di kolom usul (§42.2).
| ID | Hal | Usul penyusun dan bawaan aman | Pemutus |
|---|---|---|---|
| Q67 | Perpindahan lain dari `disablesleep` 1 ke 0 selagi lid tertutup di baterai: host tidak terdengar 10 menit selagi job jalan (`stale`), baterai di bawah 20% (`battery`), charger dicabut tanpa membuka lid, saklar dimatikan. K33 hanya menyebut job selesai | DIJAWAB (K34, 05-12): pemilik menjawab "sekalian". Yang berlaku: `pmset sleepnow` yang sama pada setiap pelepasan `disablesleep` dari 1 ke 0 di baterai dengan lid tertutup, apa pun alasannya, tanpa menunggu T-48 butir (c) (§42.2, R122). Usul semula: T-48 butir (c) dijalankan dulu. Kalau worker terukur tetap bangun, `pmset sleepnow` yang sama dipanggil tiap kali `awake` baru saja menurunkan `disablesleep` dari 1 ke 0 di baterai dengan lid tertutup, apa pun alasannya. Bawaan aman: kata K33 apa adanya, hanya `job` → `on-battery` | pemilik (K34) |

## 43. v1.4 (07-12): mesin terlihat di papan, papan di worker, dan kerja berat dibagi (K35)
Ditulis 07-12 dari pesan tugas, baca kode pada `55525a4` (rilis 1.3.6), dan bacaan baca-saja atas state host pada
hari itu. Belum ada kode. Nomor kebutuhan bagian ini U110 sampai U124, menurut pesan tugas; bagian sebelumnya
memakai R untuk kebutuhan dan U untuk rancangan TRD. Di v1.4 satu nomor U dipakai untuk kebutuhan di sini dan
rancangannya di TRD §19.3.

### 43.1 Masalah
Tiga keluhan pemilik (kutipan di §43.2):
1. Papan di host dan di worker tidak sama; app di worker tidak memuat rincian yang ada di host.
2. Semua pekerjaan terlihat dikerjakan host, padahal beban harus dibagi.
3. Di papan hanya host yang tampil sedang kerja; tidak ada keterangan tentang worker.

Temuan maintainer menurut pesan tugas (07-12, 16:14 sampai 16:20 WITA; fakta, bukan keputusan):
4. `jobs.jsonl` hari itu: 19 job `run` dan `claim`, semuanya di worker, nol fallback ke host. `sidekick stats`:
   381 job di worker sejak 27-11, 369 berhasil.
5. `board --json`: kartu `working` di host = 5 sesi chat Hermes, 2 tugas Kanban, 1 agen Orca. Itu sesi agen, bukan
   job. Kartu worker hanya job Sidekick (17 selesai, 1 macet).
6. `status`: worker beban 1,69, CPU 7%, 0 dari 2 slot terisi, menganggur. Papan tidak punya tampilan mesin, jadi
   worker yang menganggur tidak terlihat sama sekali (untuk halaman web: temuan 10).
7. Kerja berat yang tidak dibungkus `sidekick run` jalan di host: satu e2e Playwright 17,8 menit pada 07-12, dan
   build serta tes agen lain. Itu sumber kesan butir 2.
8. App berperan worker hanya membaca metriknya sendiri (`app/Sources/Model.swift:99`, `:108`).
9. Sesi agen jalan di host karena gateway-nya di sana.

Temuan penyusun (07-12, ±17:00 WITA; rincian TRD §19.2):
10. Halaman web sudah punya bagian Mesin yang menulis host dan tiap worker, juga saat menganggur
    (`cli/web/index.html:661`–`683`): nama, jalur, n dari maks job, menunggu. Yang tidak ada di sana: beban, CPU,
    RAM, dan label job. Tab Papan di app Mac tidak punya bagian itu, dan di kolom Sedang kerja mesin tanpa kartu
    tidak ditulis (`app/Sources/Board.swift:305`).
11. `board.json` sudah membawa `switch`, `running`, `maxJobs`, dan `waiting` per worker (`cli/sidekick:1305`),
    tetapi tidak beban, CPU, atau RAM; angka itu ada di `status --json`.
12. App worker tidak punya halaman Papan, Alat, dan Worker (`app/Sources/Window.swift:18`).
13. `run` tidak membawa variabel lingkungan pemanggil ke worker: perintah di worker hanya mendapat PATH Homebrew
    dan `~/.local/bin` (`cli/sidekick:15`, `:535`).
14. Bacaan penyusun atas `jobs.jsonl` pukul ±17:00 berbeda dari butir 4: 19 job mulai hari itu, 18 di worker (15
    `claim`, 3 `run`) dan 1 `claim` di host (154 dtk, gagal). Nol fallback tetap benar.

### 43.2 Keputusan pemilik
- K35 (07-12, ±16:10 WITA menurut pesan tugas) Pemilik, sambil mengirim tangkapan papan host (kolom Sedang kerja
  berisi 8 kartu, semuanya host):
  "di 1.4 perbaiki juga di host dan worker kelihatan dashboard ini. di worker tidak ada informasi se detail di host"
  "dan 1 lagi seprtinya apps masih bug, semua pekerjaan masih di handle mac mini, harusnya dibagi bebannya, biarpun macmini sanggup, tapi beban tetap harus dibagi"
  "di dashboard masih mac mini saja yang muncul running, informasi unutk worker tidak ada, jadi bingung"
  Atas usul lingkup lima butir di bawah pemilik menjawab (±16:30): "gas".
  Isi usul yang disetujui, bukan kata pemilik:
  - A. Papan selalu menampilkan host dan tiap worker (beban, CPU dan RAM, slot n dari maks, job berjalan dengan
    labelnya, saklar), juga saat menganggur. Di app Mac dan di halaman web.
  - B. App di worker menampilkan papan, mesin, dan antrean yang sama dengan host, hanya-baca. Aksi Jawab, Tutup,
    dan saklar tetap di host.
  - C1. Aturan tim: semua bot memakai `sidekick run` untuk build, tes, render, dan e2e, dengan cara mengukur
    kepatuhannya tiap minggu.
  - C2. Perintah berat otomatis dikirim ke worker.
  - C3. Papan menandai kerja berat di host yang tidak lewat Sidekick, dengan ambang yang bisa diatur, tanpa
    menghentikan prosesnya.

  K35 MENGGANTI kalimat AFD §15 bahwa app worker tidak menampilkan antrean, dan bagian DBD §13 bahwa app worker
  tidak punya Papan. Yang tetap: aksi papan R50 sampai R62 hanya di host dan halaman web-nya, U53 (kuota di web
  hanya untuk sesi yang masuk), R12 (penjaga `dataRoot`), dan aturan antre R85 untuk `run` yang diketik.

  Catatan penyusun, bukan kata pemilik:
  - Lembar jawaban dan tangkapan aslinya tidak dilihat penyusun; kata dan isi di atas disalin dari pesan tugas.
  - K35 menyetujui lingkup. K36 di bawah menjawab enam pilihan; rincian teknis lainnya di §43.4 sampai §43.6
    dan lima dokumen lain tetap usul penyusun sampai ringkasan disetujui, bukan izin implementasi.
  - Kata pemilik menyebut bug. Menurut temuan 4 sampai 7 pembagian job Sidekick sendiri berjalan; yang tidak
    terbagi adalah kerja yang tidak lewat Sidekick, dan yang kurang adalah tampilannya.

- K36 (07-12, ±18:3x WITA, Telegram; sumber: tugas pemilik Run 2b). Jawaban pemilik atas daftar usulan
  maintainer: "ikut saran mu boleh?". Yang disetujui adalah keenam pilihan berikut, bukan seluruh rancangan:
  - Q68: C2 MATI sesudah update ke 1.4; dinyalakan (`sidekick auto on`) sesudah uji nyata di dua Mac (T-52) lulus.
  - Q70: pola bawaan hanya `npx hyperframes render`, `npx remotion render`, `ffmpeg`, `blender -b`.
    Dukungan tes/build/e2e tetap dibangun, tetapi mati secara bawaan dan diaktifkan eksplisit per proyek.
  - Q72: semua slot worker penuh → ANTRE seperti `run`, memakai `queue.waitMinutes`, keluar 4 bila habis
    waktu tanpa menjalankan program; bukan alasan jalan di host. Ini MENGGANTI usul Run 1 all-busy ke host.
    Host dipakai bila semua worker mati/saklar off menurut perilaku `run` lama, bukan pembagian menurut daya host.
    Alasan pemilik (pesan tugas Run 2b): "beban tetap harus dibagi walau Mac mini sanggup".
  - Q69: ambang C3 CPU setara satu inti penuh (100%) selama 5 menit; bisa diatur di config.
  - Q71: app/web di worker memuat semua kartu dengan judul, blok Mesin, dan antrean; TANPA isi pertanyaan bot,
    aksi, kuota, atau pemakaian 9router. `board.toWorkers` mematikannya.
  - Q73: tanpa angka sasaran kepatuhan di 1.4; kumpulkan laporan empat minggu, baru tetapkan sasaran dari data.
  K36 tidak menyetujui nama field, cara shim/cache/sampling, desain, pemasangan, atau hasil uji yang belum ada.
  Aktivasi sementara untuk menjalankan T-52 adalah usul prosedur uji, dengan izin per langkah; bukan tambahan
  keputusan pemilik pada Q68.
- K37 (08-12, ringkasan maintainer atas jawaban clarify pemilik 08-12 (kanban t_b9a5652b, komentar 10:13), bukan kutipan): saklar nyala/mati worker juga ada di halaman web HP, bukan hanya di app Mac
  utama. Aksi tetap lewat host (halaman web host dengan login); papan di worker tetap hanya-baca. Menjawab
  pertanyaan terbuka DBD §21. Rincian endpoint usul penyusun (U125, BSD §12.5).
- K38 (08-12 11:28, ringkasan maintainer atas izin pemilik lewat pesan langsung, dicatat di kartu kanban,
  bukan kutipan): tambahan lingkup 1.4 = tutorial koneksi HP. README EN/ID bagian buka papan dari HP (Tailscale
  akun sama, `tailscale serve`, alamat `.ts.net`, login akun macOS, Layar Utama) tanpa alamat/akun pribadi; app
  Pengaturan tombol "Buka di HP" dengan QR dari CoreImage (tanpa dependensi), alamat dibaca dari
  `tailscale serve status`; serve belum aktif = tampilkan perintahnya, bukan QR; QR berlabel VoiceOver + alamat
  bisa disalin. Pemilik menulis ID U125/T101; ID itu sudah dipakai K37, jadi maintainer memberi U126/T104 (hal
  teknis). Rupa: DBD D-45 (desainer). Bentuk `sidekick web url` usul penyusun (BSD §12.5).
- K39 (08-12 14:51, pemilik lewat pesan langsung, dicatat di kartu kanban; jawaban pemilik "ya" atas
  pertanyaan maintainer apakah T103 masuk 1.4): batas log 50 MB per job masuk v1.4. Latar: uji T-53 menulis
  19,8 GB ke satu log dan memenuhi disk Mac mini. Rincian (ekor 1 MB per aliran, penanda baris) usul penyusun (U127).

### 43.3 Tujuan terukur
| ID | Tujuan | Ukuran |
|---|---|---|
| G22 | Pemilik melihat tiap mesin dan pembagian bebannya tanpa bertanya | T-49/T-50 mengukur jalur penuh dan lulus anggaran bersyarat TRD U112 (siklus nyata, adaptor, publikasi board/web, baca UI), bukan janji 60/120/210 dtk; laporan mingguan membedakan job Sidekick dan kerja berat host yang terdeteksi, bukan mengklaim semua kerja terukur (T-53) |

### 43.4 Kebutuhan (lanjutan §42.3; semua rincian usul penyusun)
| ID | Butir | Kebutuhan | Prioritas |
|---|---|---|---|
| U110 | A | Papan (S8 di app, S9 di web) memuat blok Mesin: host lalu tiap worker menurut urutan config, selalu, juga saat tidak ada kartu atau job | wajib |
| U111 | A | Isi tiap mesin: nama dan jenis, keadaan (menyala dengan jalurnya, dimatikan, tak terjangkau, terkunci), beban 1 menit, CPU, RAM bebas, slot n dari maks dan jumlah menunggu (worker), job berjalan dengan label dan lamanya. Host tidak punya slot dan saklar | wajib |
| U112 | A | Status dibaca tiap siklus `watch` (kerja + tidur `pollSeconds`, bawaan 30 dtk); board ditulis saat ringkasan mesin/job/heavy berubah atau 60 dtk lewat. Umur snapshot dari `machinesAt`, >3 menit tertulis di app/web; anggaran jalur penuh bersyarat di TRD U112 | wajib |
| U113 | B | App/web worker punya Papan dengan empat kolom, blok Mesin, dan antrean; kartu memuat judul, tanpa isi pertanyaan bot, aksi, kuota, dan pemakaian (K36 Q71); salinan yang terpotong karena batas kiriman ditandai jelas | wajib |
| U114 | B | Papan di worker hanya-baca: tanpa Jawab, Lanjut, Tutup, saklar, dan tanpa membuka harness. Satu kalimat menyebut aksi dilakukan di host | wajib |
| U115 | B | Host tak terjangkau atau belum mengirim: app worker menampilkan data terakhir dengan umurnya, atau keadaan kosong dengan sebabnya | wajib |
| U116 | C1 | Kontrak tim tertulis: perintah build, tes, render, dan e2e di folder dalam `dataRoot` dijalankan lewat `sidekick run`; pengecualiannya disebut | wajib |
| U117 | C1 | Laporan kepatuhan mingguan dari satu perintah: job/group-seconds lewat Sidekick (jendela 7×24 jam, `since`/`until`) dibanding kerja berat host terdeteksi (U122); hanya overlap beridentitas job host dibuang, penyebut nol → null; bukan CPU-seconds/wall-clock atau ukuran lengkap (TRD U117) | wajib |
| U118 | C2 | Kirim otomatis, opt-in: perintah yang cocok dengan daftar pola dan dijalankan tanpa awalan di folder dalam `dataRoot` berjalan lewat `sidekick run` | wajib |
| U119 | C2 | Pengecualian, jalan di tempat seperti tanpa Sidekick: folder di luar `dataRoot`, perintah interaktif, sudah di dalam job Sidekick, folder bertanda lokal, dan dimatikan lewat lingkungan. Semua slot worker terisi: ANTRE lewat antrean `run` yang ada (`queue.waitMinutes`, keluar 4 bila habis waktu), bukan pindah ke host. Semua worker mati: jalan di host lewat `run`, tercatat sebagai fallback | wajib |
| U120 | C2 | Tidak ada variabel lingkungan pemanggil yang dikirim ke worker, dan job otomatis tercatat sebagai otomatis | wajib |
| U121 | C2 | Bisa dimatikan dengan satu perintah, dan mati secara bawaan (Q68) | wajib |
| U122 | C3 | Host mencatat kerja berat yang bukan job Sidekick: kelompok proses milik akun itu dengan CPU di atas ambang selama N menit | wajib |
| U123 | C3 | Papan menandainya di blok Mesin host: nama program, CPU, sejak kapan. Tidak ada proses yang dihentikan, dan argumen perintah tidak dibawa | wajib |
| U124 | C3 | Ambang CPU, lamanya, dan daftar kecuali bisa diatur; 0 mematikan | wajib |
| U125 | K37 | Halaman web host (sesi + CSRF) punya saklar per worker di blok Mesin (rupa DBD D-44: `role=switch`, lepas lewat dialog konfirmasi), lewat `POST /action` `switch`; dicatat di `actions.jsonl`; halaman worker tanpa tombol, server worker menolak | wajib |
| U127 | K39 | Log satu job `sidekick run` (`state/logs/<id>.log`) berhenti tumbuh di 50 MB; terminal tetap menerima semua keluaran; sesudah batas, satu baris penanda lalu 1 MB terakhir tiap aliran (stdout/stderr) ditulis saat job selesai | wajib |
| U126 | K38 | Panduan buka papan dari HP di README EN/ID, dan tombol "Buka di HP" di Pengaturan app host: QR alamat `.ts.net` dari `tailscale serve status` saat halaman menjawab; tanpa Tailscale, serve belum aktif, atau laporan latar mati = sebab + jalan keluar (perintah serve), tanpa QR; app tidak menjalankan `tailscale serve` | wajib |
| U128 | K40 | Papan host menandai sesi Hermes lokal dengan `source='telegram'`, `ended_at IS NULL`, aktivitas dalam 2 hari terakhir, dan `message_count > 300`. Temukan semua profil secara dinamis. Tampilkan profil, nama sesi bila ada, jumlah pesan, dan tautan asli bila terbukti. Gunakan papan yang ada; data ini tidak ikut ke worker atau web tanpa login. Rincian dan batas: §43.9. | wajib |
| U129 | A | Tombol `Back to the old version…` di Pengaturan app host (bukan worker) hanya tampil saat `<bundle>.old` ada; satu konfirmasi, lalu app menjalankan `sidekick update back` dengan tahap dan hasil yang sama seperti pasang. Perintah CLI-nya menjadikan `.old` app sekarang, membuang app yang lebih baru, membuka ulang app, dan keluar 4 bila tidak ada app lama. Rincian: §43.10. | wajib |
| U130 | A | Saklar `Open Sidekick at login` tetap memakai item login macOS; bila macOS menolak (build ad-hoc: `Invalid argument`), Sidekick menulis agen login per pengguna yang membuka app saat login, menyebutnya sekali di baris bantuan, dan menghapusnya saat saklar dimatikan. Rincian: §43.10. | wajib |
| U131 | A | Build tetap agen (`LSUIElement`) sehingga mulai tanpa jendela; app meminta kebijakan app biasa sehingga muncul di Dock dan Cmd-Tab, dan klik ikon Dock saat tidak ada jendela membuka Ringkasan. Rincian: §43.10. | wajib |

### 43.5 Lingkup
| U132 | A | Papan web menampilkan keempat kolom berdampingan pada layar ≥1000 px CSS (iPad lanskap, desktop) tanpa bar tab; HP tetap memakai tab. Satu tata letak, tanpa saklar per perangkat; berubah sendiri saat layar diputar atau diubah ukurannya. Rincian: §43.11. | wajib |
| U133 | A | Tombol Segarkan (⌘R) ada di semua halaman app dan benar-benar membaca ulang: status, papan (langsung ke CLI, bukan salinan di disk), kuota, dan pembaruan. Sebelumnya tombol hanya ada di Ringkasan dan membaca salinan papan yang sama. Rincian: §43.11. | wajib |

| U134 | A | Segarkan menjawab selagi bekerja: tombol berganti roda berputar, paling sedikit 0,6 dtk, lalu satu baris `Dicek HH:MM` muncul ±2,5 dtk di atas isi dan diumumkan pembaca layar. Tabrakan klik diabaikan. Rincian: §43.11. | wajib |

| U135 | A | Hanya satu tombol Segarkan di app: satu item toolbar jendela, sama di semua halaman. Tombol Refresh milik halaman Papan dan Kuota dihapus karena fungsinya sama; perintah `Refresh` di panel menu bar tetap satu-satunya jalan saat tidak ada jendela terbuka. | wajib |

| U136 | A | Halaman Alat tidak lagi menaruh tombol di toolbar: `Compare again` pindah ke dalam halaman, di baris judul, sehingga toolbar jendela hanya punya satu tombol Segarkan di semua halaman. | wajib |

| U137 | A | Kuota Claude memakai `limits[]` dari jawaban provider (jendela per `kind` + nama model) dan mengabaikan `seven_day_breakdown`; payload 10-12 (`five_hour` null) tidak lagi berakhir di `shape`. | wajib |

| U138 | A | Sumber kuota keempat: `antigravity` (Google Cloud Code / Antigravity / Gemini Code Assist CLI). Kredensial dibaca dari `~/.gemini/oauth_creds.json` CLI itu (tanpa refresh), permintaan POST ke `v1internal:retrieveUserQuota`, tiap bucket jadi satu jendela (`usedPct` = 1 − remainingFraction). Akun tanpa lisensi (403) tampil sebagai galat, bukan disamarkan. | wajib |

- Masuk: U110 sampai U138 (U125 lewat K37, U126 lewat K38, U127 lewat K39, U128 tambahan pemilik 09-12; U132/U133 tambahan pemilik 10-12), di rilis v1.4.0. Kunci config, field, berkas, dan perintah barunya: BSD §12.
- Di luar: memindahkan sesi agen atau gateway ke worker; aksi apa pun dari worker (jawab, tutup, saklar, kirim
  job); menghentikan atau memindahkan proses berat yang sedang jalan; membagi beban ke host menurut angka
  (host tetap hanya dipakai saat semua worker mati); mengirim variabel lingkungan atau rahasia ke worker; kirim
  otomatis untuk perintah di luar daftar pola; kuota, kesehatan, dan statistik di papan worker; notifikasi
  Telegram untuk kerja berat di host; isian C2 dan C3 di Pengaturan app (kunci config saja).
- TERBUKA: DBD D-40 sampai D-43 (desainer) dan persetujuan ringkasan (pemilik). Q68 sampai Q73 dijawab pemilik
  lewat K36 (07-12).

### 43.6 Kriteria penerimaan
Dengan tiruan, di `cli/tests/cli.sh` dan selftest app, kecuali disebut lain. Uji di dua Mac: TRD §19.4.
- AC95 (U110, U111): host tiruan dengan satu worker menyala tanpa job → `board --json` memuat `machines[]` berisi
  host dan worker itu, dengan `load`, `cpuPct`, `memFreePct`, `running` 0, `maxJobs`, dan `jobs` kosong. Satu job
  berlabel jalan di worker → `jobs` worker itu memuat labelnya. Worker dimatikan → tetap ada, `up` `off`.
- AC96 (U112): `board.json` yang `machinesAt`-nya lebih tua dari 3 menit → app dan web menulis jam datanya.
- AC97 (U113, U114): app berperan worker dengan `~/.sidekick/board.json` tiruan → halaman Papan ada, jumlah kartu
  per kolom sama dengan berkas itu, tidak ada tombol aksi, dan kalimat hanya-baca tampil. CLI: `board answer` di
  peran worker tetap keluar 2.
- AC98 (U115): berkas itu tidak ada → keadaan kosong dengan sebab; berkas berumur 10 menit → isi tampil dengan
  umurnya.
- AC99 (U113): salinan untuk worker tidak memuat `ask`, `actions`, `chat`, `open`, `quota`, dan `usage`; ditulis
  utuh lalu diganti nama.
- AC100 (U117): data karangan start/end dipasangkan menurut ID; interval job/heavy aktif dan selesai dipangkas
  ke [since, until) 7×24 jam. Uji lintas batas minggu, job paralel, rekaman yatim, kelompok sama beririsan, dan
  kerja berat tak terkait yang bersamaan dengan job host (tetap dihitung). Hanya irisan PID/PGID milik job host
  dibuang ke `heavyOverlapSeconds`; penyebut nol → `sharePct:null`. Detik job/group-seconds bukan CPU-seconds,
  bukan wall-clock, bukan kepatuhan lengkap (aturan TRD U117); `runningJobs` dan `skipped` diuji.
- AC101 (U118): dengan `auto.projects` proyek uji ditambah eksplisit `npm test` (karena bawaan K36 tidak
  memuatnya), sesudah `auto on`, folder di dalam `dataRoot`, worker tiruan menyala, perintah dijalankan tanpa
  terminal → `npm test` lewat shim menghasilkan satu job `run` dengan `auto` true di `jobs.jsonl`, `machine`
  worker itu. Pola bawaan diuji terpisah: `npx remotion render` dan `ffmpeg` terkirim, `npm test` dan
  `npm run build` tidak sebelum tambahan proyek diaktifkan; proyek lain tetap tidak otomatis.
- AC102 (U119): keadaan yang sama, masing-masing: folder di luar `dataRoot`; `SIDEKICK_AUTO=0`; berkas
  `.sidekick-local` di folder; `npm install` (di luar pola); dipanggil dari dalam job → program aslinya
  dijalankan di tempat, nol baris baru di `jobs.jsonl`, kode keluar program itu diteruskan. Semua worker mati →
  satu job di host dengan `fallback` true dan `auto` true. Semua slot terisi (K36 Q72) → satu tiket antre di
  `state/queue/` dan program baru mulai sesudah slot bebas; `queue.waitMinutes` 0 → keluar 4 tanpa menjalankan
  program dan tanpa baris mulai, bukan pindah ke host.
  Habis waktu → event end `expired` tanpa start; gagal kirim/VPN dengan worker hidup → exit 1, tanpa mulai di host.
- AC103 (U120): variabel lingkungan karangan di pemanggil tidak muncul di baris perintah ssh tiruan.
- AC104 (U121): sebelum `auto on` tidak ada shim. Sesudah `auto off` shim masih ada, meneruskan ke program asli
  tanpa memanggil `sidekick`, dan `auto status` melapor mati.
- AC105 (U122, U123): tiruan `ps` UID/PID/PPID/PGID/`%cpu`/`comm` dengan sampel berturut ≥ambang sepanjang
  `heavy.minutes` → `machines[0].heavy` memuat nama/CPU/sejak/PGID, tanpa argumen; sampel rendah/gagal atau jeda
  memutus hitungan. UID lain dan PID job host beserta turunannya dikecualikan, proses tak terkait pada PGID sama
  tetap dihitung; PID/PGID dipakai ulang tidak menyambung interval. Tidak ada sinyal ke proses pengguna.
- AC106 (U124): `heavy.minutes` 0 → `heavy` kosong dan `ps` tidak dipanggil; nama di `heavy.exclude` tidak masuk;
  nilai di luar rentang ditolak `config set`.
- AC107 (U126): `sidekick web url --json` dengan `tailscale` tiruan: tanpa `web.port` keluar 2; Tailscale tidak
  Running → `notailscale`; serve tanpa proxy ke `127.0.0.1:<port>` → `off` + perintah untuk port itu; serve ada,
  halaman tidak 200 → `down` dengan url; 200 → `ready` dengan url `https://<nama>.ts.net:<port>` (443 tanpa port);
  mode teks mencetak url saja, keluar 1 bila belum `ready`; tidak ada panggilan `tailscale` selain baca status.
  Selftest app: JSON terdekode dan QR terbaca balik (Vision) sebagai url yang sama. Manual T99: kamera HP membuka
  url dari QR.
- AC108 (U127): `run` yang menulis 60 MB keluar 0, terminal menerima semua byte; log ≤ 50 MB + 2×(1 MB + 64 KB)
  + penanda, memuat baris `sidekick: log cut at 50 MB` dan akhir stdout serta stderr; job kecil: log utuh tanpa penanda.
- AC109 (U128; dijalankan 09-12, uji dua Mac belum): papan host menampilkan semua sesi yang memenuhi §43.9, termasuk dari profil baru,
  tanpa menggandakan DB `default`. Batas 300/301 dan jendela waktu diuji dengan jam tetap. Judul tampil sebagai teks;
  tautan yang tidak ada, tidak terbukti, atau tidak valid tidak tampil. Tanpa sumber, bagian hilang; satu DB gagal
  tidak menghilangkan profil sehat atau isi papan lain. Verifikasi baca-saja dan ketiadaan data fitur di salinan
  serta payload worker/publik. Matriks sintetis: TRD §19.9 T-56.
- AC110 (U129; dijalankan 10-12): dengan app dan `.old` di folder sementara, `update back` menjadikan `.old` app
  sekarang (versi dibaca dari `Info.plist`-nya), membuang app yang lebih baru, dan keluar 0; tanpa `.old` keluar 4
  dan app tidak berubah; `.old` tanpa versi terbaca keluar 1 tanpa perubahan; `open` yang menolak hanya dicatat,
  bukan menggagalkan undo. Di app, tombol hanya tampil di host dan saat `.old` ada; tahap dibaca dari log yang sama.
  Bukti sintetis: dua butir U129 di `cli/tests/cli.sh`.
- AC111 (U130; manual 10-12): pada build ad-hoc, menyalakan `Open Sidekick at login` menulis
  `~/Library/LaunchAgents/io.github.sidekick.login.plist` yang lolos `plutil -lint`, berisi `RunAtLoad` dan satu
  argv `open -a <bundle>`; mematikannya menghapus berkas itu; status saklar = item login aktif atau agen ada;
  bila macOS menunggu persetujuan dan agen belum ada, baris bantuan menyebut System Settings > General > Login Items.
- AC112 (U131; diukur pada build terpasang 10-12): app terdaftar sebagai app biasa (Dock dan Cmd-Tab) dengan ikon
  menu bar tetap; meluncurkan app tidak membuka jendela (0 jendela); `open` kedua — jalur yang sama dengan klik
  ikon Dock — membuka Ringkasan.
- AC113 (U132; diukur di peramban 10-12): pada lebar 1280 px keempat kolom papan tampil berdampingan (masing-masing
  ±292 px) dan tidak ada bar tab; pada 390 px bar tab ada dan hanya satu kolom terlihat. Salinan worker dan halaman
  tanpa login memakai tata letak yang sama. Memutar atau mengubah lebar layar menggambar ulang tanpa muat ulang.
- AC114 (U133): tombol Segarkan tampil di setiap halaman app dan berjalan dengan ⌘R; menekannya memanggil
  `sidekick board --json` langsung (bukan `state/board.json` yang sama) dan memuat ulang kuota tanpa menunggu
  `quota.minutes`. Belum ada tes otomatis untuk klik; bukti sekarang = build + selftest, uji klik manual menyusul.
- AC115 (U134; build 16): selama `refresh(force:)` berjalan, toolbar menampilkan roda berputar dan tombol tidak bisa
  ditekan lagi; sesudah selesai satu baris `Dicek HH:MM` tampil ±2,5 dtk lalu hilang. Waktu kerja yang <0,6 dtk
  diperpanjang supaya perubahan tetap terlihat. Belum ada tes otomatis; bukti = build + selftest, uji lihat manual.
- AC116 (U135): tiap jendela app menampilkan tepat satu tombol Segarkan; halaman Papan, Kuota, dan Alat tidak lagi
  punya tombol toolbar sendiri (Papan/Kuota tetap memuat ulang tiap 60 dtk bila `watch` mati). Satu-satunya tombol
  berlabel `Refresh` di `app/Sources` ada di `Window.swift`; ikon yang sama di halaman Alat berlabel `Compare again`
  dan itu aksi lain (membandingkan versi alat), kini di baris judul halaman.
- AC117 (U137; diukur 10-12 pada akun pemilik): kuota Claude menampilkan jendela `7d` dan `7d <model>` dari
  `limits[]` dengan persen terpakai dan waktu reset; `seven_day_breakdown` tidak muncul; tidak ada kunci mentah
  provider di `state/quota.json`. Bila `limits` tidak ada, pemetaan lama (`five_hour`/`seven_day`) tetap dipakai.
  Bukti: `state/board.json` → `claude ok [7d 100%, 7d fable 100%]`, butir tes U137 di `cli/tests/cli.sh`.
- AC118 (U138; uji sintetis, belum terlihat live): dengan `~/.gemini/oauth_creds.json` yang belum kedaluwarsa, satu
  permintaan POST ke `v1internal:retrieveUserQuota` berhasil dan tiap bucket menjadi satu jendela bernama `modelId`
  (tanpa awalan `models/`) dengan `usedPct` bulat dari `1 − remainingFraction`; 403 tampil sebagai `error http 403`.
  Tanpa berkas kredensial, sumber tidak muncul sama sekali (seperti sumber lain tanpa login). Bukti: dua butir tes
  U138 di `cli/tests/cli.sh`. Belum diuji pada akun berlisensi; akun pemilik memberi 403 SUBSCRIPTION_REQUIRED.

### 43.7 Temuan penyusun yang mengubah rancangan (rincian TRD §19.2)
1. Karena temuan 10, butir A di web berarti menambah angka dan job ke bagian yang sudah ada; di app berarti bagian
   baru.
2. Worker tidak punya jalan masuk ke host selain kunci tunnel yang tanpa shell, dan share hanya memuat
   `dataRoot`. Jadi papan untuk worker dikirim host lewat ssh status yang sudah ada, bukan ditarik worker.
3. Tes dan e2e yang memakai layanan di host (database, server lokal, port) gagal atau berbeda hasil di worker.
   Karena itu pola tes/build/e2e TIDAK ikut bawaan C2 (K36 jawab Q70): dukungannya dibangun dan diaktifkan per
   proyek. Folder bertanda lokal (U119) tetap jalan keluarnya.
4. Job otomatis yang cocok pola saat semua slot terisi ANTRE menurut antrean `run` yang ada (K36 jawab Q72),
   paling lama `queue.waitMinutes`, lalu keluar 4 tanpa menjalankan program. Ini berbeda dari perilaku lama
   perintah tanpa awalan, yang tidak pernah antre; bedanya disebut di catatan rilis dan AFD.
5. Judul sesi dan tugas semua agen akan tersalin ke tiap worker. Hari ini isinya hanya ada di host dan di sesi
   web yang masuk (Q71).

### 43.8 Pertanyaan K35 yang dijawab K36 (pemilik, 07-12)
Semua dijawab pemilik 07-12 lewat K36. Kolom keputusan mengutip pilihan yang disetujui; rincian penerapannya
tetap di TRD/BSD, bukan keputusan pemilik.
| ID | Hal | Keputusan (dijawab K36) |
|---|---|---|
| Q68 | Kirim otomatis (C2) menyala atau mati sesudah diperbarui | MATI sesudah update; dinyalakan `sidekick auto on` sesudah uji T-52 dua Mac lulus |
| Q69 | Ambang C3 | CPU setara 1 inti penuh (100%) selama 5 menit; bisa diatur di config |
| Q70 | Cakupan pola C2 bawaan | Bawaan hanya `npx hyperframes render`, `npx remotion render`, `ffmpeg`, `blender -b`. Tes/build/e2e tidak otomatis; dukungannya tetap dibangun dan dinyalakan per proyek |
| Q71 | Isi papan yang disalin ke worker | Semua kartu dengan judul, blok Mesin, dan antrean; tanpa isi pertanyaan bot, aksi, kuota, pemakaian 9router. Kunci `board.toWorkers` mematikan |
| Q72 | Job otomatis saat semua slot worker terisi | ANTRE menurut antrean `run` (`queue.waitMinutes`, keluar 4); host hanya bila semua worker mati. Mengganti usul Run 1 all-busy ke host |
| Q73 | Angka sasaran kepatuhan C1 | Tanpa angka sasaran di 1.4; laporan empat minggu dulu, sasaran dari data itu |

### 43.9 Peringatan sesi Hermes panjang (U128, AC109; ditambahkan pemilik 09-12)
- Tujuan: membantu pemilik menemukan sesi Telegram yang layak ditinjau tanpa membuka daftar sesi Hermes.
  `message_count` adalah penanda panjang riwayat, bukan ukuran token atau bukti konteks model penuh.
- K40 (keputusan pemilik, 09-12): cakup semua profil Hermes lokal tanpa daftar nama tetap, termasuk
  `default` dan `yupus`/Piplup. Tampilkan sesi `telegram` yang belum ditutup, aktif dalam 2 hari terakhir,
  dan memiliki lebih dari 300 pesan.
- Rincian desain: pindai akar `~/.hermes` dan `profiles/*`; hitung DB yang sama berdasarkan realpath hanya
  sekali dan dahulukan `default`. Gunakan `last_activity_at`, atau `started_at` jika null. Jendela bergulir
  `172800` detik mencakup tepat di cutoff dan tepat di waktu evaluasi, bukan masa depan. Sesi yang diarsipkan
  atau disembunyikan tidak ikut. Saring sebelum mengurutkan; jangan hilangkan sesi yang memenuhi syarat dengan top-20.
- Di app dan web host yang sudah login, tampilkan satu baris per sesi: profil, nama sesi bila ada, jumlah pesan,
  dan tautan Telegram asli bila ada bukti tujuan yang valid. Tanpa bukti, tampilkan teks saja. Tidak ada kartu,
  peran, halaman, atau notifikasi baru. Jika Hermes tidak ada atau hasil kosong, sembunyikan bagian ini;
  DB hilang, terkunci, atau rusak tidak boleh mengganggu sumber sehat dan isi papan lain.
- Akses DB hanya baca-saja dan tidak membuat DB. Fitur ini tidak membaca isi pesan, tidak mengubah data,
  config, cron, atau profil Hermes, dan tidak menjalankan `/new`, hapus, atau pemadatan otomatis. Jangan
  perluas allow-list worker atau sertakan sesi maupun metadata baru fitur ini dalam salinan/payload worker atau publik.
- Jejak: TRD §19.9/T-56, AFD S24, DBD D-46, BSD §12.7, IPD T105. Diimplementasikan 09-12 (`t_c84abc82`);
  T-56 lulus di suite sintetis `cli/tests/v14.sh`. Uji dua Mac dan review desain Leo belum.

### 43.10 Kembali ke versi lama, item login, dan ikon Dock (U129–U131; ditambahkan pemilik 10-12)
- Tujuan: pemilik bisa membatalkan satu pasang versi yang baru tanpa Terminal, tetap dapat jalan buka-saat-login
  walau build belum ditandatangani, dan menemukan Sidekick dari Dock seperti app biasa.
- U129: undo satu langkah saja, hanya ke `<bundle>.old` yang ditinggalkan pemasang atau pengirim app terakhir.
  App yang lebih baru dibuang (bisa diunduh lagi). Tanpa jaringan, tanpa riwayat versi, dan tidak menyentuh config,
  data, atau job. Tanpa app lama perintah keluar 4 dan tidak mengubah apa pun; `.old` tanpa versi terbaca ditolak
  lebih dulu (keluar 1) supaya kegagalan tidak setengah jalan. Bila app yang dijalankan sesudah undo menolak dibuka,
  perintah tetap berhasil dan menyebut cara membuka sendiri.
- U130: item login resmi macOS tetap pilihan pertama. Agen login hanya cadangan untuk build ad-hoc yang ditolak
  macOS: satu berkas per pengguna, satu argv `open -a <bundle>` dengan `RunAtLoad`, tanpa `KeepAlive`, tanpa daemon,
  tanpa `watch`, dan tanpa permintaan sandi. Saklar mati = item login dilepas dan berkas agen dihapus.
- U131: bundle tetap agen supaya mulai tanpa jendela; app meminta kebijakan app biasa saat mulai sehingga muncul di
  Dock dan Cmd-Tab sementara ikon menu bar tetap. Tanpa lencana, item menu baru, atau jendela kedua.
  Berlaku untuk semua peran, termasuk worker; bila worker perlu menu-bar saja, tambahkan kunci config nanti.
- Jejak: TRD §19.10, AFD S25, DBD D-47/D-48, BSD §12.8/§12.9, IPD T106. Diimplementasikan 10-12 (`f5f9419`,
  `ff50293`) untuk U129/U130 dan `117e61c` untuk U131; U128b (nama bot dan chat) di `10c3025`.

### 43.11 Papan lebar di web dan Segarkan yang membaca ulang (U132, U133; ditambahkan pemilik 10-12)
- Tujuan: papan bisa dipakai dari iPad atau desktop saat jauh, dan tombol Segarkan di app tidak lagi terasa mati.
- U132: ambang satu arah 1000 px CSS. Di atas ambang: empat kolom sejajar, bar tab tidak dirender, judul kolom
  menjadi judul bagian. Di bawah ambang: tab seperti sekarang. Tidak ada pilihan tema atau saklar "mode desktop",
  tidak ada parameter URL, dan tidak ada deteksi perangkat selain lebar layar; memutar iPad atau mengubah lebar
  jendela menggambar ulang tanpa memuat ulang halaman. Tata letak ini dipakai juga oleh salinan worker dan
  halaman tanpa login karena isinya sama, hanya izin aksinya yang berbeda.
- U133: Segarkan = baca ulang sekarang. Ia memakai jalur papan langsung ke CLI (`board --json`) alih-alih membaca
  salinan `state/board.json` yang ditulis `watch` tiap siklus, sehingga hasilnya bisa berbeda dari tampilan
  sebelumnya; kuota juga dimuat ulang tanpa menunggu `quota.minutes`, dan pembaruan ikut diperiksa. Tombolnya
  pindah dari halaman Ringkasan ke jendela, jadi semua halaman memilikinya. Tidak ada notifikasi, jendela, atau
  tombol kedua; ⌘R tetap jalan.
- U136: halaman Alat punya aksi sendiri (`Compare again` = membandingkan versi alat antara host dan worker). Aksi
  itu tidak digabung ke Segarkan karena artinya berbeda, tetapi dipindah dari toolbar ke baris judul halaman, supaya
  di toolbar tidak ada dua ikon panah yang tampak sama.
- U135: satu tombol. Sebelumnya halaman Papan dan Kuota masing-masing menambah tombol Segarkan sendiri ke toolbar
  jendela, sehingga di halaman itu terlihat dua tombol dengan arti yang mirip. Keduanya dihapus; yang tinggal satu
  tombol jendela yang membaca papan **dan** kuota sekaligus.
- U134: umpan balik. Roda berputar di tempat tombol selama membaca ulang, dan satu baris `Dicek HH:MM` (teks yang
  sudah dipakai panel menu bar) tampil singkat di atas isi. Tidak ada dialog, spanduk tetap, bunyi, atau notifikasi
  sistem. Dua klik beruntun tidak memulai dua pembacaan.
- Jejak: TRD §19.11, AFD S26, DBD D-49, BSD §12.10, IPD T107.

## 44. v1.4.3 (15-12): sub-agent Hermes terlihat di kartu induknya (K41)
- K41 (15-12) Pemilik bertanya: "sub agent yang kerja itu tidak bisa terlihat di sidekick?" dan "kita tidak ada todo
  list dan lain” ya? kanban list atau apa gt?". Penyusun mengusulkan jumlah sub-agent aktif ditempel ke kartu chat
  induknya (bukan kartu sendiri) dan Kanban tetap satu-satunya daftar tugas tim. Pemilik: "gas".
- Masalah (diukur 15-12, 11:49 dan 12:01 WITA): adaptor `hermes-chat` membuang sesi `source='subagent'`. Satu bot
  menjalankan 8–9 sub-agent dari satu chat. Chat induk tidak menulis pesan lebih dari 10 menit karena menunggu
  `delegate_task`, jadi papan 1.4.2 tidak menampilkan bot itu sama sekali.
- U141 (wajib): sesi `subagent` dengan `ended_at` kosong dan pesan dalam 10 menit terakhir (jendela 3000 pesan yang
  sama dengan kartu chat AC14) dihitung pada kartu chat induknya (`parent_session_id`) sebagai field `subs`. Induk dengan
  `subs` ≥1 tampil di Bekerja walau induknya sendiri diam. Sub-agent tidak pernah menjadi kartu sendiri. App dan
  web menulis "· N sub-agent" di baris waktu kartu; salinan papan di worker ikut membawa `subs`.
- Di luar lingkup: sub-agent milik worker Kanban (induknya sesi `kanban`; perlu pemetaan sesi ke tugas; TERBUKA,
  pemutus: pemilik; diputuskan K42, lihat §45); daftar tugas kedua di luar Kanban (usul penyusun: tidak dibuat, supaya tidak ada dua sumber
  kebenaran); nama atau isi tugas tiap sub-agent.
- AC119 (U141): fixture `cli/tests/cli.sh`, induk diam 2000 dtk dengan satu sub-agent aktif, satu sub-agent yang
  `ended_at`-nya terisi, dan satu sub-agent basi: kartu induk `working` dengan `subs` = 1, kartu tanpa sub-agent
  tidak punya `subs`, sesi sub-agent tidak punya kartu. Bukti live di IPD T109.
- Jejak: TRD §19.12, AFD §30, DBD §26 (D-50), BSD §12.11, IPD T109.

## 45. v1.4.4 (15-12): sub-agent omp dan worker Kanban (K42)
- K42 (15-12) Penyusun melaporkan sub-agent omp (tugas `task`) dan sub-agent worker Kanban belum terhitung, lalu
  mengusulkan pola U141 untuk keduanya. Pemilik: "gas".
- Masalah (diukur 15-12): omp menyimpan tugas sub-agent sebagai `<sesi>/<Nama>.jsonl` (bersarang satu folder lebih
  dalam), sedangkan adaptor hanya membaca berkas sesi teratas; 9 berkas tugas dalam 7 hari. Worker Kanban adalah sesi
  Hermes `source='kanban'`; sub-agentnya tidak punya kartu dan tidak dihitung (16 sesi historis pada satu profil).
- U142 (wajib): berkas tugas omp di folder sesi (semua kedalaman, kecuali `changes.jsonl`) yang ditulis dalam 10
  menit terakhir dan baris terakhirnya bukan jawaban akhir (`stopReason` stop/aborted/error/length) atau
  `session_exit` dihitung sebagai `subs` kartu omp. Kartu omp yang dibuang karena folder Orca yang sama (spec §7)
  menyerahkan hitungannya ke kartu Orca itu. Kartu `working` dengan `subs` ≥1 tidak dinyatakan diam (2 jam).
- U143 (wajib): sub-agent aktif (aturan U141) yang induknya sesi `kanban` dihitung pada kartu tugas Kanban yang
  id-nya ada di prompt worker (`# Kanban task t_…`, boleh didahului skill yang dimuat). Gagal membaca `state.db`
  tidak menggagalkan sumber Kanban; hitungan hilang saja.
- Di luar lingkup: nama/isi tugas sub-agent; sub-agent Claude Code, Codex, OpenCode.
- AC120 (U142) dan AC121 (U143): fixture `cli/tests/cli.sh`; omp: dua tugas aktif (satu bersarang) dihitung, tugas
  selesai, `session_exit`, basi, dan `changes.jsonl` tidak; hitungan sesi milik Orca pindah ke kartu Orca. Kanban:
  satu sub-agent aktif pada `t_run`, prompt diawali skill; sesi worker tidak menjadi kartu chat.
- Jejak: TRD §19.13, AFD §30, DBD §26, BSD §12.11, IPD T110.

## 46. v1.4.5 (17-12): clean tidak gagal karena `brew cleanup` (K43)
- K43 (17-12) Pemilik melihat banyak run Sidekick gagal. Analisis 22 dari 139 run hari itu (15,8%): 3 di antaranya
  `sidekick: clean` di MacBook, padahal `mo clean` berhasil (1,35 GB, 117 item).
- Masalah (log 17-12): Mole 1.76 mencatat `REMOVED brew cleanup (owner command: 15.3MB)` tanpa path; penjaga
  `own` menghitung label itu "1 path(s) outside known caches" → `clean run` exit 1 walau bersih-bersih sukses.
- U144 (wajib): owner command yang tidak menyebut path (teks setelah "REMOVED " tidak berawalan `/`) tidak dihitung
  sebagai path di luar cache. Path nyata di luar daftar cache (mis. `~/Documents`) tetap gagal seperti sebelumnya.
- Di luar lingkup: daftar cache yang diizinkan; pesan galat; perilaku Mole saat pembersihan berjalan.
- AC122 (U144): fixture `cli/tests/cli.sh` — `brew cleanup (owner command: 15.3MB)` lolos, `$CH/Documents
  (owner command: rogue)` tetap exit 1.
- Jejak: TRD §19.14, IPD T111.

## 47. Belum dirilis (28-12): pembersih worker dan disk penuh
- Sumber: pemakaian 1.4.7 pada 27-12. Status: usulan maintainer, ditinjau lewat PR.
- Masalah: pembersihan otomatis di worker gagal tanpa ada yang tahu, salinan proyek lama di `~/.sidekick/work`
  tidak pernah dibuang, dan job tetap dikirim ke worker yang disknya hampir penuh.
- U145 (wajib): path berisi spasi dilindungi utuh. Path yang baru muncul di antara dua uji kering ikut dilindungi,
  paling banyak 3 kali; sesudah itu `clean run` tetap berhenti tanpa menghapus.
- U146 (wajib): `clean run <worker>` membuang folder kerja yang isinya hanya nama `syncExclude`, yang job terakhirnya
  selesai lebih dari 3 hari lalu, tanpa pid hidup dan tanpa berkas terbuka. Hanya nama itu yang dihapus, dibaca
  harfiah dan bukan sebagai pola. Isi lain, juga yang baru masuk selagi folder dibersihkan, bisa jadi hasil yang belum
  tertarik: tidak dihapus, hanya dihitung. Folder yang kemasukan isi selagi dibersihkan tinggal di nama yang tidak
  dipakai job, jadi job berikutnya dari proyek yang sama tidak menghapusnya. Daftar berkas terbuka tidak terbaca =
  tidak ada folder yang dihapus dan pembersihan gagal (U147).
- U147 (wajib): pembersihan otomatis yang gagal menjadi peringatan kesehatan worker sampai satu pembersihan berhasil;
  kegagalan berikutnya, otomatis atau dengan tangan, tidak menghilangkannya. Folder kerja yang tidak bisa diperiksa
  juga berarti gagal, termasuk kalau daftar berkas terbuka tidak terbaca; worker tanpa folder kerja tidak gagal karena
  itu. Sebabnya terlihat lewat `clean check`, yang tidak menghapus apa pun.
- U148 (usulan): `run` tidak mengirim job ke worker dengan sisa disk di bawah `run.minDiskGB` (bawaan 15,
  0 = mati). Worker lain yang cukup mengambilnya; kalau tidak ada, job ditolak dengan kode 4 dan tidak pindah ke host.
  Begitu juga kalau worker lain itu sibuk dan antrean mati (`queue.waitMinutes` 0).
- U149 (wajib): memori app tidak terus tumbuh selama jendela utama terbuka. Terukur 12 GB di satu worker
  dengan 1.4.7. AC127: `rust/app/tools/memory.sh` lulus, dan uji papan aktif minimal 2 jam datar.
- Di luar lingkup: daftar cache yang diizinkan, ambang `clean.thresholdGB`, folder kerja berisi hasil.
- AC123 (U145), AC124 (U146), AC125 (U147): `rust/tests/clean.rs`. AC126 (U148):
  `a_worker_with_a_full_disk_gets_no_job` dan `a_full_disk_and_a_busy_worker_without_a_queue_reject_the_job` di
  `rust/tests/run.rs`.
- Jejak: TRD §19.15–§19.16, BSD §7.2, §9.4, §11.2, AFD §10, DBD §27, IPD T112–T113. U149 tidak mengubah data, alur,
  atau rupa.
