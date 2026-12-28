# TRD — Sidekick

- Pemilik: pemilik proyek · Penyusun: maintainer · Versi 1.3 · 2026-12-01 · Status: draft 1.3; bagian v1.3 (§15): tujuh butir dijawab pemilik 01-12 (PRD K20, K21), rincian `claim` dan batasan job CI disetujui (K22), sembilan butir lagi lewat K23, U62, U64, U75, dan U76 lewat K24 (02-12), U77 lewat K25 (02-12), PRD Q45 lewat K26 (02-12), cara rilis dan bawaan U77 lewat K27 (03-12); hasil uji 02-12 di §15.3, catatan build di §15.7; susulan rilis 1.3.1 dan 1.3.2 dengan hasil uji 03-12 dan 04-12 di §15.8; bagian v1.3.3 (§16): pokoknya disetujui pemilik lewat PRD K28 (04-12), Q46–Q55 dijawab lewat PRD K29 (04-12), cara kerjanya rancangan penyusun; warna kuota (§17) lewat PRD K30 (04-12), hanya tampilan; keduanya dibangun dan dirilis di 1.3.3 pada 04-12; susulan 1.3.3 dan 1.3.4, hasil uji 04-12, dan rancangan v1.3.5 (PRD K31; Q58–Q65 dijawab lewat PRD K32, 05-12; belum ada kode) di §18; hasil uji nyata 05-12 dan perbaikan v1.3.6 (PRD K33, 05-12; U109, diperluas lewat PRD K34, 05-12) juga di §18; rancangan v1.4 (PRD K35, 07-12: lingkup disetujui pemilik; PRD K36, 07-12 ±18:3x WITA: Q68–Q73 dijawab pemilik; rincian teknis tetap usul penyusun sampai ringkasan disetujui; belum ada kode) di §19; usulan yang tidak ditanyakan belum ditinjau pemilik
- Disusun bersama agen LLM (Claude Fable 5.2). Kebutuhan: lihat PRD.md §4.

## 1. Arsitektur
```
Host (Mac mini)                                   Worker (MacBook)
┌──────────────────────────────┐   ssh/rsync     ┌──────────────────────────┐
│ Sidekick.app (SwiftUI)       │ ─────────────▶  │ Sidekick.app (mode worker)│
│  MenuBarExtra + Window       │  kabel TB → LAN │  status lokal, job masuk  │
│  StatusPoller (30 dtk)       │  → VPN          │ LaunchAgent: tunnel port  │
│ sidekick CLI (bash, 1 berkas)│ ◀── ssh -L ──── │  (ssh -N -L 20128)        │
│ state/ (jobs.jsonl, status)  │                 │ LaunchAgent: mount SMB    │
│ SMB share: akar data (SSD)   │ ◀── smbfs ───── │  /Volumes/<akar>          │
└──────────────────────────────┘                 └──────────────────────────┘
```
- **CLI dulu, app membaca.** `sidekick` (bash, turunan langsung `kerja-di-macbook` + `macbook-saklar` +
  `samakan-alat-macbook` yang sudah teruji) yang mengerjakan semua aksi. App hanya membaca status dan memanggil CLI.
  Alasan: bot memakai CLI tanpa UI; logika teruji tidak ditulis ulang; app tetap tipis.
- **Tanpa daemon baru di host, sampai v1.0.** Status diambil app lewat satu panggilan ssh per siklus (pola prototipe
  SwiftBar `macbook.30s.sh`, 0,77 dtk per siklus diukur 27-11). v1.0 menambah satu proses: `watch` (LaunchAgent) yang
  membaca log job dan berkas harness, menulis `state/board.json`, dan mengirim Telegram.
- **Banyak worker (R17–R19, Keputusan pemilik 27-11: "untuk case kita memang 1 host tapi ini kan mau aku share free di github, adakan fitur multi workernya".)** Satu host, 1–N worker. Status diambil paralel, satu ssh per worker;
  pemilihan worker dan kunci ada di CLI supaya bot dan app memakai aturan yang sama.

## 2. Stack
| Bagian | Pilihan | Alasan |
|---|---|---|
| App | Swift 6, SwiftUI, `MenuBarExtra` + `Window`, macOS 14+ | Native, tanpa dependensi; MenuBarExtra stabil sejak 13 |
| Notifikasi | `UserNotifications` | Bawaan |
| Mulai saat login | `SMAppService.mainApp` | Bawaan sejak 13, tanpa helper |
| CLI | bash + `/usr/bin/ssh`, `rsync`, `caffeinate`, `launchctl` | Sudah ada di macOS; skrip sekarang terbukti |
| Penyimpanan | JSON (config) + JSON Lines (riwayat) | Ukuran kecil; lihat BSD.md |
| Build/rilis | `app/build.sh` (swiftc + actool + xcstringstool, tanpa proyek Xcode), tanda tangan ad-hoc; CI `.github/workflows/build.yml` di runner GitHub-hosted `xcode-27`, Xcode 27.2 dipatok (SDK macOS 27; sumber: actions/runner-images `xcode-27-arm64-Readme.md`, dibaca 28-11). `macos-26` (Xcode 26.6, Swift 6.3.3) ditolak: compiler crash di IRGen `Screens.swift` (run 46108536446); syarat build = Xcode 27+; rilis zip + DMG (T8) | Q1: tanpa notarisasi (pemilik 27-11). Tanpa runner self-hosted: repo akan publik |
| Bahasa | String Catalog `Localizable.xcstrings`, en (dasar) + id | Q4 (pemilik 27-11) |

Tanpa dependensi pihak ketiga di v0.1. v1.0 memakai yang sudah ada di macOS: `sqlite3`, `curl`, `security`, dan `ruby` untuk server berkas lokal (dokumentasi 11).

## 3. Integrasi
- **SSH:** memakai `~/.ssh/config` pengguna; Sidekick hanya menyimpan nama alias (`worker-cable`, `worker-lan`,
  `worker-vpn`). Kunci tidak pernah dibaca app. `BatchMode=yes`, `ConnectTimeout=3`.
- **Urutan jalur:** kabel → LAN → VPN. Kabel link-local (169.254.x) berubah tiap colok; R14: cari ulang lewat
  `ssh worker-lan 'ifconfig bridge0'` lalu tulis override HostName ke config Sidekick (bukan `~/.ssh/config`).
- **Pilih worker (R18):** `--on <nama>` → tag cocok → worker on, tanpa kunci, beban 1 menit terendah (diambil saat
  `run`, batas 3 dtk per worker) → host. Pilihan + alasan dicatat di riwayat.
- **Kunci (R19):** `mkdir state/lock/<nama>` (atomik) berisi pid; dilepas lewat `trap` saat selesai; kunci dengan pid
  mati dibersihkan saat `run` berikutnya.
- **Sinkron job:** `rsync -a --delete` ke `~/.sidekick/work/<nama>-<hash8>/` (sejak 1.3.1 satu folder per slot, §15.8 butir 3), jalankan dengan `caffeinate -i`,
  tarik `rsync -a -u`, bersihkan kecuali `node_modules`. Gagal tarik → salinan dibiarkan (cegah hilang data). Sejak K31 (v1.3.5): kirim gagal dan run terputus tidak lagi meninggalkan folder (U98, §18.3).
- **Port diteruskan:** LaunchAgent di worker menjalankan `ssh -N -L 127.0.0.1:<port>:127.0.0.1:<port>`; kunci
  terbatas di `authorized_keys` host: `restrict,port-forwarding,permitopen="127.0.0.1:<port>",command="/usr/bin/false"`.
- **SSD:** mount SMB `smb://<host>.local/<share>` dari worker; LaunchAgent cek tiap 60 dtk, diam bila host tak
  terjangkau.
- **Alat:** `brew leaves`, `brew list --cask`, `npm ls -g`, `uv tool list` di kedua sisi; selisih dikurangi daftar
  kecuali.

## 4. Keamanan
- Rahasia tidak disimpan app: tidak ada sandi, token, atau kunci di config/riwayat. Riwayat menyimpan perintah apa
  adanya → peringatan di README: jangan menaruh rahasia di argumen.
- Kunci tunnel dibatasi satu port, tanpa shell (diuji 27-11: "Could not request local forwarding" untuk port lain,
  shell ditolak).
- Share SMB tanpa tamu, enkripsi SMB3 wajib (`sharing -g 000 -E 1`); app menampilkan peringatan bila share
  mengizinkan tamu.
- Penjaga akar data (R12) di CLI, bukan di app, supaya bot tidak bisa melewatinya.
- App tanpa sandbox (perlu menjalankan ssh/rsync); Hardened Runtime tetap aktif.

## 5. Kinerja
- Siklus status ≤ 2 dtk (ssh tunggal, batas 6 dtk); app tidak membekukan UI (async).
- Ukuran bundel < 10 MB.
- Angka acuan (27-11): iperf3 kabel 18,9 Gbit/s; ping kabel 0,4 ms; Tailscale rata-rata 31 ms.

## 6. Operasi
- Log CLI: `~/Library/Logs/Sidekick/cli.log` (rotasi 5 MB).
- Satu job berat per worker (R19). Job saat semua worker sibuk/off jalan di host dan ditandai `fallback`.
- Putus di tengah job → job tidak diulang otomatis (dicatat `interrupted`), pengguna mengulang.

## 7. Batasan
- Worker lewat kabel dibatasi port Thunderbolt host (Mac mini M4: 3 di belakang; sebagian bisa terpakai SSD/layar).
  Worker lain lewat LAN: 1 GbE ≈ 10× lebih lambat untuk sinkron berkas dibanding kabel (18,9 Gbit/s diukur 27-11).
- Rilis tanpa notarisasi: unduhan lewat browser diblok Gatekeeper; pengguna membuka lewat System Settings →
  Privacy & Security → Open Anyway (macOS 15+ tidak lagi menerima Control-klik Open). README EN/ID memuat langkahnya.
- Tutup layar = tidur kecuali `pmset disablesleep 1` (butuh sudo, di luar app; app hanya menampilkan statusnya).
- Login SMB butuh sandi akun host sekali (Keychain); app tidak meminta atau menyimpannya.

## 8. Arsitektur v1.0
```
Host                                                                    Sumber baca-saja
┌───────────────────────────────────────────────────────────────┐
│ sidekick CLI (bash, satu berkas)                              │   ~/.hermes/kanban.db, ~/.hermes/profiles/*/state.db
│  run/claim/release → jobs.jsonl (+ state/running)             │   ~/.claude/projects, ~/.omp/agent/sessions
│  watch (LaunchAgent, tiap 30 dtk)                             │◀── ~/.codex/sessions, opencode.db
│    ├ notifikasi + Telegram                                    │   ~/.gemini/antigravity-cli/conversations
│    ├ board --json → state/board.json                          │   9router usageHistory (mode ro)
│    └ usage --json → state/usage.json                          │
│  ruby httpd 127.0.0.1:web.port → state/web/ (index + json)    │
│ Sidekick.app: Baca state/board.json, atau panggil CLI kalau   │
│  watch tidak jalan                                            │
└───────────────────────────────────────────────────────────────┘
```
- Satu penulis: hanya `watch` yang menulis `state/board.json` dan `state/usage.json`. App tidak menulis apa pun ke sana.
- Sumber dibaca hanya-baca: `mode=ro` untuk sqlite, dengan cadangan `immutable=1` hanya kalau berkas `-wal` kosong.
- Halaman web statis. Tidak ada titik tulis, tidak ada autentikasi di dalam app; jalan masuk satu-satunya
  `tailscale serve` yang dijalankan pemilik.

## 9. Komponen baru v1.0
| Bagian | Pilihan | Alasan |
|---|---|---|
| `watch` | bash + `launchctl`, satu instans (`mkdir` kunci) | tanpa layanan baru; bisa diuji di bash |
| Telegram | `curl` ke Bot API, token dari Keychain lewat `security`, dikirim lewat `curl -K -` (stdin) | token tidak pernah di argumen proses |
| Server web | `/usr/bin/ruby -run -e httpd`, terikat 127.0.0.1, hanya folder `state/web/` | bawaan macOS, tanpa dependensi; `tailscale serve` di macOS Standalone tidak bisa menyajikan berkas |
| Papan | `jq` + `sqlite3` membaca transkrip dan DB | alat bawaan; sumber pihak ketiga berformat JSONL/sqlite |
| App | tab Papan baru, dibaca dari `board.json` | app tetap tipis, logika di CLI |

## 10. Keamanan v1.0
1. Label, judul, dan alasan adalah teks tak tepercaya: di-escape sebagai JSON, di web ditulis sebagai teks, dan
   perintah `open` dijalankan sebagai argv tanpa shell.
2. Token Telegram hanya di Keychain; tidak ada di argumen proses, log, config, atau `jobs.jsonl`.
3. Halaman web statis, 127.0.0.1, tanpa titik tulis. Pembaca dibatasi ACL Tailscale.
4. Sinkron berkas config hanya menulis di bawah folder rumah worker, mode 600, dengan cadangan `.sidekick-bak`.
5. Sinkron otomatis memegang kunci worker dan tidak pernah mengubah host.
6. Sidekick tidak pernah membuka DB atau berkas alat lain dalam mode tulis.

## 11. Kinerja v1.0
- Siklus `watch` ≤10 dtk. Ukur 29-11: transkrip 1,8 dtk, 9router 1,4 dtk, 13 profil Hermes 0,9 dtk, Orca 0,27 dtk,
  Kanban 0,09 dtk.
- Papan digambar ulang tiap 60 dtk; halaman web membaca `board.json` tiap 30 dtk.
- Lima baris log job dibaca dari berkas log yang sudah ada, tanpa menyalin.

## 12. Batasan tambahan v1.0
- Fitur v1.0 butuh macOS 15+ di host karena `/usr/bin/jq`. Syarat app v0.1 (macOS 14) tidak berubah.
- `kind`, `label`, dan `quiet` opsional di `jobs.jsonl`; app versi lama mengabaikannya.
- Harness di luar tujuh yang disebut PRD §13 tidak punya adaptor.
- Diagram arsitektur di §1 tetap berlaku untuk jalur job; §8 menambah jalur papan dan notifikasi.

## 13. v1.1: `clean` (R38–R48)
Tanda dan arti `mole:` di rujukan: PRD §16.

### 13.1 Arsitektur
```
Host                                              Worker
sidekick clean check|run host ── mo (lokal)
sidekick clean check|run <w>  ── ssh ───────────▶ mo (di worker, HOME worker)
watch ── sisa < ambang dan diam ──▶ claim → daftar lindung → dry-run → saring → mo clean → release
state/clean/<mesin>.json (hasil check dan run terakhir) ◀── dibaca app
```
- CLI tetap pusat (§1): `cmd_clean` baru di `cli/sidekick`, didaftarkan di `case` `cli/sidekick:1335`, hanya untuk
  peran host (`cli/sidekick:1339`). App dan `watch` memanggil perintah yang sama.
- Worker lewat jalur ssh yang ada (`reach`, `cli/sidekick:97`) dengan `REMOTE_ENV` (`cli/sidekick:13`).
- Non-interaktif, stdin `/dev/null`. Temuan penyusun: tanpa TTY `mo clean` langsung jalan di tingkat user
  (`mole:bin/clean.sh:1742`), dan `mo purge` menolak tanpa `--yes` (`mole:lib/clean/project.sh:2441`).
- Batas waktu memakai `/usr/bin/timeout` (baru ada sejak macOS 27.2; runner CI 27.0.1 belum punya), lewat fungsi `cap`
  yang jatuh ke `perl` `alarm` kalau berkas itu tidak ada (kode keluar 142, bukan 124). `[USUL]` U21: check 300 dtk, run 900 dtk;
  lewat batas = gagal, dicatat, dicoba lagi paling cepat sesudah `minHours`.
- Kunci worker: `run` memakai `claim`/`release`, pola `watch_parity` (`cli/sidekick:986`–`989`); worker terkunci atau
  off ditolak (`cli/sidekick:317`), jadi tidak bentrok dengan job. Host tidak punya kunci (`cli/sidekick:315`): diam
  = `state/running/` kosong dan beban di bawah batas (PRD Q11). `check` tidak mengunci, dilewati kalau mesin sibuk.
- Pemicu: `watch_clean` baru, dipanggil dari `watch_once` sesudah `watch_parity` (`cli/sidekick:1037`) dengan cap
  waktu seperti `parity-at` (`cli/sidekick:974`). Sisa disk diambil dari status yang sudah dibaca tiap siklus
  (`df -k /`, `cli/sidekick:377`), tanpa ssh tambahan.

### 13.2 Temuan penyusun tentang Mole 1.75.0 (baca kode dan uji `--dry-run` di HOME tiruan, 30-11)
1. Tidak ada opsi memilih target: `mo purge` hanya menerima `--paths`, `--dry-run`, `--include-empty`, `--yes`,
   `--debug` (`mole:bin/purge.sh:341`–`363`). Daftar target tetap, 34 nama (`mole:lib/clean/purge_shared.sh:18`–`53`).
2. Target BISA dibatasi lewat daftar lindung: purge memuat whitelist yang sama dengan clean (`mole:bin/purge.sh:35`)
   dan pola glob cocok lintas folder (`mole:lib/core/app_protection.sh:775`). Uji: proyek karangan dengan 8 artefak,
   whitelist berisi `/*/node_modules`, `/*/venv`, `/*/vendor`, dan satu path persis → calon hapus tinggal 4 (`.next`,
   `.turbo`, `dist`, `__pycache__`).
3. Mole tidak memeriksa git-ignore (nol `check-ignore` di kodenya). Di uji yang sama, folder `build` yang tidak
   di-ignore tetap jadi calon hapus.
4. Berkas whitelist yang ada menggantikan bawaan opsional Mole (`mole:lib/core/base.sh:541`); proteksi wajib tetap
   (`mole:lib/core/base.sh:199`). Uji: tanpa berkas 25 pola aktif; dengan berkas berisi satu baris tinggal 11 + 1, dan
   `~/.gradle/daemon` yang tadinya terlindung jadi calon hapus.
5. `mo clean` juga mengosongkan Trash (`mole:lib/clean/user.sh:403`; dilewati bila `~/.Trash` di whitelist,
   `user.sh:43`), menjalankan `brew cleanup --prune=30` (`mole:lib/clean/brew.sh:376`), dan prune Docker hanya untuk
   engine lokal (`mole:lib/clean/dev.sh:1630`).
6. `mo clean` memindai `.next`, `__pycache__`, `.dart_tool`, dan `build` di samping `.dart_tool`, di bawah
   `purge_paths` (`mole:lib/clean/caches.sh:282`, `453`). Dari daftar dry-run 15:39 (8,05 GB, 217 item), 6,97 GB ada di `dataRoot`: 33 path di-ignore git (6,69 GB,
   termasuk satu folder `build` 2,56 GB) dan 6 path bukan di dalam repo (0,28 GB). Di HOME: 1,08 GB.
7. Penghapusan permanen, bukan ke Trash: 23 sesi `mo clean` di `mo history` host mencatat `trashed` 0. Tidak ada
   jalan mundur selain membuat ulang.
8. Purge non-interaktif memilih semua yang tidak baru (`mole:lib/clean/project.sh:3539`), umur minimum 7 hari
   (`project.sh:17`), dan keluar 1 kalau pemindaian tidak tuntas (`mole:bin/purge.sh:313`).
9. Hasil pindai tidak stabil: dry-run purge 15:40 = 13,2 GB / 31 item dalam 23 dtk. Diulang 16:49 di bawah
   `taskpolicy -b` saat beban 1 menit 17–24 = 2,55 GB / 9 item dalam 287 dtk; dua akar pindai kena batas waktu Mole
   sendiri (status 124), exit 1. Dua hal berubah sekaligus, jadi belum jelas mana penyebabnya (T-14).
10. `sudo -n true` gagal di kedua Mac, jadi tingkat sistem selalu dilewati (`mole:lib/core/sudo.sh:331`).

### 13.3 Rancangan (usulan penyusun) dan butir uji terbuka
- `[USUL]` U22 Blok daftar lindung. Sebelum tiap `run`, Sidekick menulis ulang blok di antara baris `# >>> sidekick`
  dan `# <<< sidekick` di `~/.config/mole/whitelist` mesin itu (berkas sementara lalu `mv`); baris di luar blok tidak
  disentuh. Kalau berkas belum ada, bawaan opsional Mole disalin dulu ke dalamnya (temuan 4). Isi blok:
  `~/Library/Logs`, `~/.Trash`, folder data Sidekick, `clean.whitelist[]`, dan pola golongan lapor (`/*/node_modules`,
  `/*/venv`, `/*/.venv`, `/*/vendor`, `/*/bin`, `/*/obj`, `/*/.gradle`, `/*/Pods`).
- `[USUL]` U23 Saringan git-ignore. Sidekick membaca calon dari dry-run, menjalankan `git check-ignore` per path di
  `dataRoot`, dan menambahkan path yang tidak di-ignore atau bukan di dalam repo ke blok sebagai path persis. Baru
  sesudah itu `mo` dijalankan sungguhan.
- `[USUL]` U24 Dua tahap. `mo clean` (dengan U22 dan U23) hidup begitu fitur dipasang. `mo purge --yes`
  (`clean.purge`, bawaan `false`) menyala hanya sesudah T-12 lulus.
- `[USUL]` U25 Versi dipatok. Purge otomatis hanya jalan pada Mole mayor.minor yang lulus tes (1.75); versi lain =
  purge dilewati dan dilapor, karena nama target baru di Mole tidak masuk pola U22.
- `[USUL]` U27 App tidak menjalankan `clean` untuk host secara langsung: ia menaruh permintaan di `state/clean/` dan
  `watch` mengerjakannya dalam satu siklus. Alasan: proses turunan app yang membaca `dataRoot` memunculkan dialog
  privasi volume lepas-pasang dan macet (`cli/sidekick:442`).
- TERBUKA T-12 (maintainer, uji): format baris dry-run bukan kontrak Mole. Pada uji 16:49 pembaca sederhana menangkap
  8 dari 9 baris; satu baris memakai `~/`, bukan path mutlak. Sampai ada pembaca yang lulus fixture, U23 untuk purge
  belum bisa dipercaya.
- TERBUKA T-13 (maintainer, sesudah PRD Q15): `mo` di worker ada di `/usr/local/bin`, di luar PATH `REMOTE_ENV`.
  Sidekick mencari `mo` di mana, dan apakah dua pasangan Mole boleh berdampingan.
- TERBUKA T-14 (maintainer, ukur): lama `mo clean` di bawah U26, apakah host tetap responsif, dan apakah prioritas
  latar membuat batas waktu pindai Mole terlewat sehingga hasilnya sebagian (temuan 9). Belum diukur; pembersihan
  sungguhan tidak dijalankan saat menyusun dokumen ini.
- TERBUKA T-15 (maintainer, uji): `mo clean --whitelist` (menu Mole) menulis ulang berkas hanya dengan kepala dan
  pola (`mole:lib/manage/whitelist.sh:94`–`96`), jadi baris penanda blok U22 hilang dan entri Sidekick lama tampak
  sebagai milik pengguna. Cara mengenali milik sendiri tanpa penanda belum dirancang.
- TERBUKA T-16 (maintainer, uji): bagian App leftovers `mo clean` membuang data app yang sudah dihapus sesudah 30
  hari (`mole:lib/clean/apps.sh:5`). Belum diperiksa apakah itu memenuhi K11; di HOME tiruan data karangan di
  `~/Library/Application Support` tidak menjadi calon hapus.
- TERBUKA T-17 (maintainer, uji): `watch` jalan sebagai LaunchAgent, dan jalur status yang ia pakai sengaja tidak
  membaca isi `dataRoot` (`cli/sidekick:442`). Belum diuji apakah proses turunannya boleh memindai volume lepas-pasang tanpa dialog privasi. Kalau
  ditolak, cache di `dataRoot` (6,97 dari 8,05 GB pada dry-run 15:39) tidak terjangkau pembersihan otomatis host.

### 13.4 Keamanan
1. Tidak pernah `sudo`, tidak pernah meminta sandi (R48, AC27).
2. `mo` tanpa `--dry-run` hanya dipanggil sesudah blok daftar lindung tertulis dan terbaca ulang (AC22).
3. `dataRoot` hanya tersentuh lewat `purge_paths` yang diatur pengguna di Mole. Sidekick tidak menulis `purge_paths`
   dan tidak menambah akar pindai. Path di `dataRoot` yang lolos hanya yang di-ignore git (U23).
4. Entri `clean.whitelist[]` divalidasi `config set`: path mutlak atau berawalan `~/`, tanpa `..`, tanpa karakter
   kendali (aturan Mole, `mole:lib/core/base.sh:495`–`518`); selain itu exit 2.
5. Folder backup dan milik runner CI tidak pernah menjadi argumen `mo` (K13, R48).
6. Sidekick tidak menghapus berkas sendiri untuk fitur ini. Semua penghapusan dilakukan Mole dan tercatat di
   `~/Library/Logs/mole/operations.log`.
7. Pengecualian atas §10 butir 6: blok bertanda di `~/.config/mole/whitelist` adalah satu-satunya berkas alat lain
   yang ditulis Sidekick. Berkas Mole lainnya hanya dibaca.

### 13.5 Dampak I/O
- Catatan 30-11: Mac mini membeku saat SSD dibebani. Pembersihan memindai dan menghapus ribuan berkas di SSD yang sama.
- `[USUL]` U26: `mo` dijalankan di bawah `/usr/sbin/taskpolicy -b` (prioritas latar dan I/O disk dibatasi, diwarisi
  proses anak; terukur prioritas 20 → 4) dan hanya saat mesin diam (K12). `nice` saja tidak membatasi I/O.
- Satu pembersihan pada satu waktu di seluruh host (kunci `state/clean/lock`), tidak bersamaan dengan `parity`.
- Siklus `watch` tidak menunggu: pembersihan dilepas ke latar, siklus berikut melihat kuncinya dan lewat (AC19 tetap).

### 13.6 Batasan v1.1
- Angka sisa disk memakai GB desimal, sama dengan app (`app/Sources/Theme.swift:152`); `df -g` menampilkan GiB.
- Ukuran dari dry-run adalah perkiraan Mole. Yang dicatat sebagai hasil = selisih sisa disk sebelum dan sesudah.
- Tanpa Mole fitur ini mati sendiri; bagian lain Sidekick tidak bergantung padanya.

## 14. v1.2: aksi papan dan login web (R49–R63)
Tanda dan arti `hermes:` di rujukan: PRD §23.

### 14.1 Arsitektur
```
HP ── HTTPS, tailnet ──▶ tailscale serve ──▶ 127.0.0.1:web.port, server web (Ruby WEBrick, anak watch)
                                              ├ POST /login ── sandi lewat stdin ──▶ /usr/bin/dscl . -authonly
                                              ├ GET /board.json (perlu sesi) ◀── state/board.json
                                              └ POST /action ──┐
Sidekick.app ── tombol di kartu ───────────────────────────────┤ argv tanpa shell, teks lewat stdin
                                                               ▼
       sidekick board answer|resume|close <id-kartu> ── argv ──▶ hermes kanban comment|unblock|archive
         cek ulang ~/.hermes/kanban.db (mode ro) · satu baris state/actions.jsonl
```
- CLI tetap pusat (§1). Aksi hanya ada di `cmd_board` (`cli/sidekick:1014`); app dan server web memanggil perintah
  yang sama, jadi validasi dan catatan aksi tidak ditulis dua kali.
- `[USUL]` U38 Server web = satu berkas Ruby dengan WEBrick di samping `index.html` (`cli/sidekick:1252`), ikut bundel
  app (`app/build.sh:21`), dijalankan `web_serve` hanya saat `web.login` menyala. Tetap terikat 127.0.0.1, tetap anak
  `watch` dan mati bersamanya (`cli/sidekick:1285`). Ia hanya mengenal rute BSD §8.4, membaca `state/board.json`
  langsung, dan tidak menyajikan isi folder. Tanpa `web.login`, server statis yang ada (`cli/sidekick:1262`) dipakai
  apa adanya, dengan salinan `board.json` tanpa field v1.2 (BSD §8.2).
- `[USUL]` U39 Server tidak pernah memanggil `hermes`. Untuk aksi ia menjalankan `sidekick board …`.
- Sidekick tetap tidak membuka DB Kanban dalam mode tulis (§10 butir 6); yang menulis adalah CLI `hermes` sendiri.
  `tailscale serve` tetap dijalankan pemilik (`cli/sidekick:1251`).

### 14.2 Temuan penyusun (30-11; baca kode dan perintah baca-saja, tidak ada perintah tulis yang dijalankan)
1. Argumen (`hermes kanban <sub> --help`): `comment [--author A] [--max-len N] task_id text…`; `unblock [--reason R]
   task_ids…`; `complete [--result R] [--summary S] [--force] task_ids…`; `archive task_ids…`; `block [--kind K] task_id
   reason…`; pilihan global `--board <slug>`. `--` sebelum id diterima (`show --json -- <id>`, exit 0).
2. `hermes` tidak ada di PATH `watch` (`cli/sidekick:1236`); di host ia ada di `~/.local/bin`. Dipanggil dengan jalur
   penuh dari lingkungan sesempit PATH itu, `show --json` tetap jalan. Satu panggilan `show`: 1,6 dtk (3 kali ukur).
3. Tanpa `--board`, `hermes kanban` memakai papan yang sedang aktif; adaptor membaca `~/.hermes/kanban.db`
   (`cli/sidekick:816`), yaitu papan `default`. Kalau papan aktif diganti, aksi tanpa `--board` mengenai papan lain.
4. `unblock` mengembalikan tugas ke `ready`, atau ke `todo` selama masih ada induk terbuka
   (`hermes:kanban_db.py:3551`); 1 dari 15 tugas `blocked` di host punya induk terbuka. Adaptor hanya menampilkan
   `running`, `blocked`, dan `done` hari ini (`cli/sidekick:820`): tugas yang sudah dijawab hilang dari papan.
   Hitungan blokir tidak dihapus oleh `unblock`, dan blokir berikutnya yang sejenis menaikkannya; pada hitungan 2
   tugas dipindah ke `triage`, bukan `blocked` (`hermes:kanban_db.py:115`, `3235`–`3240`). Semua 15 tugas itu
   berhitungan 1, dan DB host sudah mencatat 63 kejadian `block_loop_detected`. Jadi kalau bot bertanya lagi sesudah
   dijawab, pertanyaan keduanya masuk `triage` dan tidak tampil di papan. Urutannya dibaca dari kode, belum diuji
   (T-22).
5. Komentar ikut dibaca bot saat tugas jalan lagi (`hermes:kanban_db.py:3916`). `unblock --reason` menulis komentar
   `UNBLOCK: …` dalam satu panggilan, tetapi penulisnya mengikuti profil aktif (`hermes:kanban.py:1020`). `unblock`
   ditolak kalau env `HERMES_KANBAN_TASK` terpasang (`hermes:kanban.py:1022`).
6. Pertanyaan bot ada di `payload.reason` kejadian `blocked` terakhir, tabel `task_events`: 164–614 karakter pada 15
   tugas itu, tidak ada yang kosong; kueri untuk semuanya di bawah 0,01 dtk. Membuka DB dengan `mode=ro` secara
   langsung tidak selalu berhasil: sedikitnya 4 panggilan di sesi ini gagal dengan `unable to open database file`, di
   waktu lain 20 dari 20 berhasil. `sq` sudah menangani keadaan ini (`cli/sidekick:787`).
7. Untuk Tutup: `block` pada tugas `blocked` ditolak, atau hanya mengisi jenis blokir yang belum ada
   (`hermes:kanban_db.py:3125`). `complete` menolak penutupan tanpa bukti dan meminta `--result` atau `--summary`
   (`hermes:kanban.py:931`). `archive` tidak punya subperintah pembatal di `hermes kanban --help`. Induk `done` atau
   `archived` melepas anaknya (`hermes:kanban_db.py:3829`); 2 dari 15 tugas `blocked` punya anak yang menunggu.
8. Id tugas = `t_` dan 8 digit heksa (`hermes:kanban_db.py:988`), 15 dari 15 cocok. Fixture tes memakai `t_dec`,
   `t_blk`, `t_old` (`cli/tests/cli.sh:389`, `391`).
9. Username bot: tidak ada kunci username di `.env` profil (yang dibaca hanya nama kunci), `config.yaml`, atau
   `profile.yaml` (28 berkas, semua profil). Di sumber Hermes hanya ditemukan pengambilan saat jalan lewat `getMe`,
   yang butuh token; tidak ditemukan yang menulisnya ke berkas. Bentuk tautan menurut dokumen Telegram:
   `https://t.me/<username>?text=<teks>`; teks masuk kolom ketik, tidak terkirim sendiri.
10. Ruby 2.6.10 dan WEBrick 1.9.1 (gem bawaan) ada di `/usr/bin/ruby` macOS 27.2.1 dan termuat dengan lingkungan
    kosong, bersama `open3`, `securerandom`, `json`. Server statis yang sekarang (`ruby -run -e httpd`) sudah memakai
    WEBrick yang sama (`un.rb` bawaan Ruby), jadi tidak ada dependensi baru.
11. `dscl` mengimpor `getpass(3)` (`nm -u /usr/bin/dscl`). Menurut halaman man-nya fungsi itu membaca dari `/dev/tty`
    kalau ada, baru dari stdin; paling panjang 128 karakter, sisanya dibuang. Dari brief penyusunan, tidak diulang di
    sesi ini: sandi salah = exit 10 dalam ±1 dtk.
12. `pwpolicy -getaccountpolicies` di host hanya berisi aturan isi sandi; tidak terlihat aturan yang mengunci akun.
    `accountPolicyData` akun host mencatat `failedLoginCount` 2, terakhir 30-11 20:09, sebelum sesi penyusunan ini.
    Apakah itu berasal dari uji `dscl` di brief tidak dipastikan (T-20).
13. `tailscale serve` menambah header `Tailscale-User-Login` untuk lalu lintas tailnet dan membuang header itu kalau
    dikirim dari luar; Funnel dan perangkat bertanda tidak membawanya (dokumen Tailscale Serve).
14. Halaman web menggambar ulang seluruh isi tiap 30 dtk (`cli/web/index.html:448`, `464`), jadi isi kolom ketik ikut
    hilang. Di app, kartu adalah satu elemen VoiceOver yang menyembunyikan anaknya (`app/Sources/Board.swift:275`), dan
    klik kartu menjalankan `open` dengan keluaran dibuang (`app/Sources/Board.swift:62`): untuk kartu Hermes Kanban
    tidak ada yang tampil. Dibaca dari kode, tidak diuji di app.

### 14.3 Rancangan (usulan penyusun) dan butir uji terbuka
- Urutan Jawab mengikuti K16: `comment`, lalu `unblock`. Argv di BSD §8.5: `--board default` dipatok (temuan 3),
  `--author owner` (`[USUL]` U41), `--` sebelum id supaya teks berawalan `-` tidak terbaca sebagai pilihan, teks sebagai
  satu unsur argv. Teks jawaban terlihat di daftar proses selama `hermes` jalan; itu bukan rahasia.
- Dua panggilan berarti ada keadaan setengah jadi: komentar tertulis, blokir belum terbuka. Itu dilaporkan (R51), dan
  `resume` membukanya tanpa komentar kedua. Satu panggilan `unblock --reason` (temuan 5) menghindari keadaan itu,
  tetapi tidak dipakai: penulisnya tidak bisa diatur, teksnya diberi awalan, dan K16 menyebut dua langkah.
- `[USUL]` U46 Mencari `hermes`: PATH ditambah `~/.local/bin`, `/opt/homebrew/bin`, `/usr/local/bin`, bisa diganti env
  `SIDEKICK_HERMES_PATHS` (pola `mo`, `cli/sidekick:574`). Batas waktu 30 dtk per panggilan (`/usr/bin/timeout`,
  seperti §13.1). Lingkungan prosesnya dipatok: `HERMES_KANBAN_HOME` = `$HOME/.hermes`, yaitu folder yang dibaca
  adaptor (`cli/sidekick:816`), dan tanpa `HERMES_KANBAN_TASK`, `HERMES_KANBAN_DB`, `HERMES_KANBAN_BOARD`. Alasan:
  Hermes menentukan letak papan dari env itu lebih dulu, lalu `HERMES_HOME`, baru HOME (`hermes:kanban_db.py:401`–`409`,
  `552`); tanpa patokan, aksi bisa menulis ke papan yang bukan papan yang ditampilkan. Dibaca dari kode, belum diuji
  (T-18).
- Validasi id dua lapis: bentuk `hermes-kanban:t_[a-z0-9]{1,32}`, lalu tugas itu dibaca ulang dari DB (mode ro, lewat
  `sq`) dan harus `blocked` serta cocok dengan aksinya. Tidak terbaca = tidak dijalankan. Isi `board.json` dan kiriman
  browser tidak dipercaya.
- Teks jawaban: 1–2000 karakter sesudah dipangkas, UTF-8 sah, karakter kendali selain baris baru dibuang.
- Alur login (R55–R57), berhenti di cek pertama yang gagal: header `Tailscale-User-Login` ada dan `Origin` sama dengan
  `Host` (403) → belum terkunci (429) → nama akun = `id -un` (401) → `dscl . -authonly` dengan sandi lewat stdin (401)
  → sesi dibuat dan cookie dikirim (204). Dua macam 401 itu sama-sama dihitung sebagai gagal. Tiap permintaan
  sesudahnya: cookie dicocokkan dengan sesi di memori, lalu umur diam dan umur mutlak dicek.
- `[USUL]` U45 Dengan login menyala, `/login` dan `/action` menolak (403) permintaan tanpa header
  `Tailscale-User-Login`. Funnel dan perangkat bertanda jadi tidak bisa mencoba sandi; akibatnya HP yang terdaftar
  sebagai perangkat bertanda juga tertolak. Proses lokal di host bisa memalsukan header itu; ia memang sudah bisa
  menjalankan `dscl` sendiri. Isi header dicatat sebagai pelaku.
- Sesi hanya di memori server (token acak 32 bita); server mulai ulang = masuk lagi. Aksi dijalankan satu per satu.
- TERBUKA T-18 (maintainer, uji): `comment`, `unblock`, `archive` sungguhan di papan uji buatan sendiri: kode keluar,
  teks berawalan `-`, teks berisi baris baru. Belum dijalankan; sesi ini baca-saja.
- TERBUKA T-19 (maintainer, uji): `dscl` membaca `/dev/tty` lebih dulu (temuan 11), jadi server harus melepas terminal
  kendali sebelum memanggilnya. Juga sandi berhuruf non-ASCII dan sandi lebih dari 128 karakter (ditolak, tidak
  dipotong).
- TERBUKA T-20 (maintainer, uji; menyentuh akun, perlu izin pemilik): apakah `dscl . -authonly` yang gagal menaikkan
  hitungan gagal macOS, dan apakah itu bisa mengunci akun di Mac yang punya aturan kunci.
- TERBUKA T-21 (maintainer, uji di HP): tautan `t.me/<username>?text=` membuka chat bot dengan teks terisi di Telegram
  iOS dan macOS.
- TERBUKA T-22 (maintainer, ukur di papan uji): sesudah `unblock`, berapa lama sampai bot mengambil tugas; apa yang
  terjadi kalau gateway Hermes mati; dan apakah pertanyaan kedua bot benar masuk `triage` (temuan 4). Menentukan angka
  10 menit di R63.
- TERBUKA T-23 (maintainer, uji): server WEBrick dengan POST, cookie, dan stdin ke proses anak belum dicoba; yang
  dicek di sesi ini hanya bahwa pustakanya termuat (temuan 10). Juga cookie `Secure` berawalan `__Host-` dan isi
  header `Host` serta `Origin` di balik `tailscale serve`, dua aksi bersamaan, dan siklus `watch` tetap ≤10 dtk (AC19).

### 14.4 Keamanan
1. Sandi Mac membuka seluruh Mac. Jalurnya hanya: badan POST lewat HTTPS → memori server → stdin `dscl`. Tidak pernah
   di argv, env, log, `actions.jsonl`, pesan galat, atau berkas; badan `/login` tidak pernah dicatat. Dari `tailscale
   serve` ke server ia lewat loopback tanpa TLS; menyadapnya butuh hak root atau akses BPF di host.
2. `dscl` dipanggil dengan jalur mutlak. Nama akun harus sama dengan `id -un` (`[USUL]` U43); nama lain dijawab 401
   yang sama tanpa memanggil `dscl`. Sandi kosong ditolak. Env `SIDEKICK_DSCL` dan `SIDEKICK_WEB_USER` hanya untuk tes
   (IPD); keduanya hanya bisa dipasang oleh akun yang sama.
3. Batas percobaan dihitung Sidekick sendiri, untuk semua pengirim sekaligus, dan bertahan saat server mulai ulang
   (`state/watch/login-fails`); selama masa tolak sandi benar pun ditolak. Akibat yang diterima: orang di tailnet bisa
   membuat login web tertolak 15 menit. App dan CLI tidak terpengaruh. Batas 5 per 15 menit masih memberi paling
   banyak 480 tebakan per hari, dan aturan sandi host hanya menuntut 4 karakter (temuan 12): untuk sandi lemah itu
   belum cukup (PRD Q22).
4. Cookie `__Host-sidekick`: `Secure; HttpOnly; SameSite=Strict; Path=/`. Tiap POST wajib membawa token CSRF sesi di
   header `X-Sidekick-CSRF`, `Content-Type: application/json`, dan `Origin` yang sama dengan `Host`. Tiap jawaban
   membawa `Cache-Control: no-store` dan CSP `frame-ancestors 'none'`, supaya tombol tidak bisa ditumpangi bingkai.
5. Semua proses anak dijalankan sebagai argv tanpa shell: `dscl`, `sidekick`, `hermes`. Tidak ada teks dari browser
   yang menjadi bagian baris perintah shell atau SQL.
6. Teks dari bot (`ask`) tak tepercaya seperti judul (§10 butir 1): ditulis sebagai teks, tidak pernah sebagai HTML.
7. Tautan Telegram dirakit dari `board.bots` yang divalidasi `config set` dan dari id tugas; teksnya di-enkode.
8. CLI tidak menambah hak: proses milik akun yang sama sudah bisa memanggil `hermes kanban` langsung. Catatan aksi
   membedakan jalur `web`, `app`, dan `cli`.
9. Pengecualian atas §10 butir 3: dengan `web.login` menyala server web punya titik tulis dan autentikasi sendiri.

### 14.5 Batasan v1.2
- Tanpa CLI `hermes` aksi mati sendiri (R62); login, papan, dan bagian lain Sidekick tidak bergantung padanya.
- Login dan aksi web butuh `/usr/bin/ruby` dengan WEBrick. Tanpa itu dan dengan `web.login` menyala, halaman tidak
  disajikan sama sekali dan `doctor` FAIL: server tidak boleh diam-diam turun ke halaman tanpa login.
- Hanya papan `default` Hermes, hanya di host. Akun Mac bersandi kosong tidak bisa login di web.
- Sidekick tidak tahu apakah bot benar-benar lanjut sesudah blokir terbuka; ia hanya melihat status tugas (R63).
- Tugas yang sudah dijawab dan jatuh ke `todo` karena menunggu induknya tidak tampil di papan sampai induknya selesai.

## 15. v1.3: kuota model dan worker (R64–R91)
Tanda, HASIL-SPIKE, dan RENCANA: PRD §30. Jawaban pemilik 01-12 atas tujuh butir terbuka: PRD K20 dan K21;
persetujuan atas rincian `claim` dan batasan job CI: K22; atas U49, U53, U55–U58, dan U67: K23; atas U62, U64, U75, dan U76: K24;
atas pokok U77 (tidur worker): K25; atas PRD Q45 (sumber `claude` di mesin pemilik): K26; atas cara rilis v1.3 dan
bawaan U77 (mati): K27. Usulan yang masih
bertanda `[USUL]` belum ditanyakan ke pemilik. Hasil uji 02-12 ditulis di butir uji §15.3 tanpa nilai id. Pilihan
maintainer saat membangun dan selisihnya dengan dokumen ini: §15.7.

### 15.1 Arsitektur
```
Tiap Mac (host atau worker)                                   Penerbit token
sidekick quota ── baca login CLI lokal ── cap 10 curl -K - ──▶ GET kuota (satu permintaan per sumber)
   └ tulis hasil: host state/quota.json · worker ~/.sidekick/quota.json   (tanpa token)
Host: watch ── tiap quota.minutes ──▶ quota (dilepas ke latar) ── ssh cat ──▶ ~/.sidekick/quota.json tiap worker
        └ board.json.quota ──▶ app host · server web ──▶ HP
Worker: app (sesi layar) ── tiap quota.minutes ──▶ sidekick quota --json ──▶ tampil di app worker
Host: watch ── tiap 5 menit ── ssh ──▶ pembaca kesehatan di worker ──▶ state/health/<worker>.json ──▶ app, Telegram
Host: run ── semua slot terisi ──▶ tiket state/queue/ ── menunggu ──▶ slot kosong, giliran tertua ──▶ jalan
```
- CLI tetap pusat (§1): `cmd_quota`, `cmd_health`, `cmd_stats` baru di `cli/sidekick`, didaftarkan di `case`
  `cli/sidekick:1672`. `quota` berlaku untuk semua peran (`cli/sidekick:1676`, seperti `usage`).
- Antrean tidak punya daemon (§1): yang menunggu adalah proses `run` (atau `claim --wait`) itu sendiri.
- Adaptor kuota memakai pola sumber papan: satu fungsi per sumber, semua jalan bersamaan, kode keluar 3 = sumber
  tidak ada di mesin itu dan dilewati, satu sumber gagal tidak menghilangkan yang lain (`cli/sidekick:1005`–`1017`).
- Di host hanya `watch` yang menulis `board.json` (§8); kuota masuk lewat jalur yang sama dengan `usage`
  (`cli/sidekick:1339`–`1341`). Worker tidak punya `watch`, jadi di sana app yang memanggil CLI (U54).

### 15.2 Temuan penyusun (01-12; baca kode, nama kunci, dan halaman man; endpoint provider tidak dipanggil di sesi ini)
1. Codex (HASIL-SPIKE): `~/.codex/auth.json` dengan `auth_mode` `chatgpt` → GET `https://chatgpt.com/backend-api/wham/usage`
   dengan `Authorization: Bearer`, `ChatGPT-Account-ID`, `OpenAI-Beta: codex-1`, `originator: codex_cli_rs` → 200, walau
   `last_refresh` 8 hari sebelumnya. Isi: `plan_type`; `rate_limit.primary_window` (5 jam, `limit_window_seconds`
   18000) dan `secondary_window` (7 hari, 604800), masing-masing `used_percent` dan `reset_at` (epoch);
   `rate_limit.limit_reached`; `credits.balance` (teks); `model_usage.<model>.available_at`. Jawaban yang sama memuat
   email dan dua id akun. Nama kunci berkas (dibaca penyusun, tanpa nilainya): `OPENAI_API_KEY`, `auth_mode`,
   `last_refresh`, `tokens` (`access_token`, `account_id`, `id_token`, `refresh_token`); mode 600.
2. Claude Code (HASIL-SPIKE): token di butir Keychain `Claude Code-credentials` (JSON `claudeAiOauth` dengan
   `accessToken`, `expiresAt`, `refreshToken`) atau di `~/.claude/.credentials.json` (kunci yang sama, mode 600). Di
   host keduanya tidak berlaku: butir Keychain bertoken kosong, berkas kedaluwarsa 27-11 → 401 `OAuth access token has
   expired`. GET `https://api.anthropic.com/api/oauth/usage` dengan `Authorization: Bearer`, `anthropic-beta:
   oauth-2025-04-20`, `anthropic-version: 2023-06-01`. Bentuk sukses menurut kode 9router 0.5.123, belum pernah
   dilihat penyusun: `five_hour`, `seven_day`, `seven_day_<model>` berisi `utilization` dan `resets_at`; `limits[]`
   (`weekly_scoped`); `extra_usage`. Skala `utilization` dan satuan `expiresAt` tidak diketahui (T-24; terlihat
   02-12: skala 0–100 dan milidetik, lihat butir uji T-24).
3. 9router 0.5.123 (HASIL-SPIKE): `/api/usage/<connectionId>` menjawab 401 tanpa cookie sesi dashboard
   (`auth_token`); kunci API tidak berlaku. Membaca token dari DB 9router tidak dipilih dan tidak dilakukan.
4. `sidekick usage` membaca `usageHistory` 9router sejak tengah malam (`cli/sidekick:1131`–`1141`): hitungan
   request dan token, bukan kuota.
5. Refresh token OAuth oleh Sidekick akan memutar refresh token; CLI pemiliknya lalu memegang token lama dan bisa
   terputus dari loginnya.
6. Membaca Keychain milik app lain memunculkan dialog izin macOS sekali per app pembaca. Spike 01-12 membaca isi
   butir Claude Code di host (HASIL-SPIKE); apakah dialog sempat muncul tidak tercatat. Atas nama proses apa izin itu
   melekat kalau pembacanya `/usr/bin/security`, dan apa yang terjadi lewat ssh tanpa sesi layar, belum diuji (T-27).
   Dicek 01-12 pada butir milik Sidekick sendiri: `security find-generic-password` tanpa `-w` mengembalikan atribut
   butir tanpa isinya.
7. Jalur rahasia yang sudah ada di kode: token Telegram dibaca dari stdin dan disimpan di Keychain layanan
   `io.github.sidekick` (`cli/sidekick:1150`, `1172`–`1174`, `1438`); permintaan dikirim dengan `curl -K -`, jadi token
   tidak pernah ada di argv (`cli/sidekick:1177`).
8. Kunci worker = satu symlink per worker (`cli/sidekick:158`–`165`); `pick` melewati worker terkunci
   (`cli/sidekick:198`) dan `claim` menolaknya (`cli/sidekick:334`). Dari 232 job worker di `jobs.jsonl` host
   (27-11 16:10 sampai 01-12 15:20; 212 di antaranya job luar) paling banyak 1 berjalan bersamaan.
9. `durationMs` ditulis di tiap baris selesai (`cli/sidekick:310`, `360`): 231 dari 232 job worker punya durasi,
   jumlahnya 11,5 jam, median 119 dtk, terlama 41 menit, 3 gagal. `prune` memangkas ke 2000 baris terakhir saat
   berkas melewati 1 MB (`cli/sidekick:228`–`230`); tepat sesudah dipangkas tersisa kira-kira 1000 job, dan pada
   112 job per hari (30-11) itu sekitar 9 hari.
10. Job di worker jalan di bawah `caffeinate -i` (`cli/sidekick:296`), yang hanya menahan tidur karena diam dan
    hanya selama job. Halaman man: `-s` menahan tidur sistem dan hanya berlaku saat memakai listrik; lid tidak
    disebut. Worker pemilik tidur saat lid ditutup (RENCANA).
11. Bisa dibaca tanpa sudo (dicek di host 01-12): `pmset -g therm`, `pmset -g batt`, `sysctl -n kern.boottime`,
    `sw_vers -productVersion`, `fdesetup status`, dan `defaults read /Library/Preferences/com.apple.SoftwareUpdate`
    (kunci `AutomaticallyInstallMacOSUpdates`, `AutomaticDownload`, `CriticalUpdateInstall`). Disk dan beban sudah
    dibaca tiap siklus (`cli/sidekick:389`–`399`). `powermetrics` menolak jalan tanpa root.
12. Skrip suhu (RENCANA): `/usr/local/sbin/sidekick-suhu`, milik root, tanpa argumen, satu sampel `powermetrics`
    1 detik (tekanan suhu Nominal, Moderate, Heavy, Trapping, atau Sleeping, dan daya CPU/GPU), dengan aturan
    `/etc/sudoers.d/sidekick-suhu` yang hanya mengizinkan perintah itu tanpa argumen. Terpasang di worker pemilik;
    dari host `sudo -n` jalan tanpa sandi dan perintah lain ditolak (uji RENCANA 30-11).
13. Dengan FileVault menyala, sebelum sandi diketik sesudah restart, cara masuk ssh yang biasa (kunci) tidak
    tersedia; hanya login bersandi yang diterima, dan itu membuka volume data (man `apple_ssh_and_filevault`, sejak
    macOS 26). `reach` membuang teks galat ssh (`cli/sidekick:121`), jadi worker seperti itu sekarang tercatat tak
    terjangkau saja. `sshfix` memetakan `Permission denied` ke perbaikan kunci (`cli/sidekick:1499`).
14. `softwareupdate --install` punya `--user` dan `--stdinpass` untuk masuk sebagai owner, hanya di Apple silicon
    (`softwareupdate --help`). Apakah sandi itu selalu diminta belum diuji.
15. App tidak punya pemeriksa pembaruan (tidak ada rujukan ke rilis di `app/Sources`); CLI ikut di dalam bundel
    (`app/build.sh:21`) dan versi keduanya dipatok sama saat rilis (`tools/release.sh:7`).
16. App menulis ulang seluruh `workers[]` saat menyimpan Pengaturan (`app/Sources/Model.swift:326`–`327`) dan struct
    worker-nya hanya mengenal tujuh kunci (`app/Sources/Model.swift:279`): kunci baru di `workers[]` hilang kalau app
    tidak ikut diubah. Kunci tingkat atas yang tidak dikenal app dipertahankan (`app/Sources/Model.swift:330`).

Sesudah K20 (dibaca 01-12 16:57 dari `jobs.jsonl` host, 274 job sejak 27-11 16:10):
17. 245 job masuk lewat `claim` dan 29 lewat `run`. Dari 262 job yang jalan di worker, 242 lewat `claim`. Dari 29
    `run`, 8 jalan di host bertanda `all-busy` dan 1 bertanda `all-off`.
18. `claim` tidak pernah jatuh ke host: worker terkunci → keluar 1 seketika (`cli/sidekick:334`). `clean` dan
    `parity` memanggil `claim` dan membaca keluar 1 sebagai sibuk, lalu melewati worker itu (`cli/sidekick:722`,
    `1279`). Skrip CI yang memanggil `claim` ada di luar repo; dibaca kemudian (T-33, §15.3).
19. `run` mencatat jam mulai sebelum memilih worker (`cli/sidekick:258`, `268`) dan baru menulis baris mulai serta
    `running/<id>` sesudahnya (`cli/sidekick:286`–`287`). Job yang menunggu di dalam `pick` tidak akan terlihat di
    `status` atau papan, dan `durationMs`-nya akan memuat waktu tunggu.
20. Alat MCP `run` membunuh job sesudah `timeoutSeconds`, bawaan 600 (`cli/sidekick:1629`, `1638`). Deskripsi alat
    itu dan teks `usage` menjanjikan jatuh ke host (`cli/sidekick:1602`, `21`), begitu juga `README.md:6`–`8`.
21. Status akhir selain `ok` dan `rejected` dihitung gagal oleh `watch` (`cli/sidekick:1167`) dan oleh app
    (`app/Sources/Model.swift:125`), jadi status baru ikut dinotifikasi dan tampil sebagai gagal tanpa perubahan lain.
    Pesan kelas `info` dibuang dari kotak keluar sesudah 1 jam, kelas `fail` sesudah 24 jam
    (`cli/sidekick:1195`–`1196`).
22. Lama 262 job worker itu: median 118 dtk, persentil 90 253 dtk, persentil 95 444 dtk; 8 lebih dari 10 menit, 2
    lebih dari 30 menit, terlama 2491 dtk (41 menit).
23. Dibaca, tidak dijalankan: tiga cek di `cli/tests/cli.sh` menguji perilaku yang diubah K20, yaitu baris 85 (job
    ketiga jalan di host), 155 (`claim` kedua keluar 1), dan 161 (`run` jalan di host bertanda `all-busy`). Dua cek
    lain, baris 333 dan 611, menuntut `parity` dan `clean` tidak jalan di worker yang sedang memegang satu job.
24. `watch` memulai `clean` otomatis hanya di worker yang `busy`-nya bukan true, dan menulis jam percobaan sebelum
    `clean` jalan (`cli/sidekick:1321`–`1325`). Kalau `busy` diubah artinya menjadi semua slot terisi, worker yang
    sedang memegang satu job terlihat diam: `clean` ditolak kunci, tetapi jam percobaannya sudah tercatat, jadi
    pembersihan tertunda `clean.minHours`.
25. Dari awal riwayat sampai bacaan itu paling banyak 1 job berjalan bersamaan di worker (dihitung dari pasangan
    baris mulai dan selesai). Beban 19–27 pada 10 inti dan memori 72% bebas di RENCANA tercatat dalam keadaan itu.

Sesudah K25 (dibaca 02-12; hasil uji 02-12 ada di butir uji §15.3):
26. Saklar worker hanya ada di host: `switch` menulis `state/switch/<nama>` dan tidak menghubungi worker
    (`cli/sidekick:368`–`377`), dan saklar yang dimatikan dengan tangan membuat `wstate` kembali tanpa ssh
    (`cli/sidekick:147`). Yang ditulis host ke worker hanya `running.json`, bersama job (`cli/sidekick:181`, `296`).
    Jadi worker tidak tahu saklarnya menyala atau mati.
27. Selama saklar menyala host sudah membuka satu ssh ke worker tiap siklus status untuk metrik
    (`cli/sidekick:433`). `watch` memanggil status tiap `pollSeconds` (`cli/sidekick:1335`, `1430`), app juga
    (`app/Sources/Model.swift:387`–`391`).
28. App tidak punya kait saat keluar: keluar = `NSApp.terminate` (`app/Sources/App.swift:156`, `184`) dan tidak ada
    `applicationWillTerminate` di `app/Sources`. Di sana juga tidak ada `caffeinate` atau `pmset`:
    `worker.keepAwake` belum ada di kode.
29. `disablesleep` tidak ada di halaman man `pmset` (dicari di host 02-12: nol baris). `pmset -g` di host mencetak
    baris `SleepDisabled` bernilai 1: host pemilik juga memasangnya. Bentuk keluaran saat nilainya 0 belum terlihat
    (T-35).
30. `/usr/bin/pmset` milik root, mode 755, berbendera `restricted` (`ls -lO`, host 02-12): tidak bisa diganti akun
    pengguna, berbeda dari berkas di `/usr/local/sbin` (butir 12). Halaman man `sudoers`: perintah yang ditulis
    dengan argumen hanya cocok kalau argumennya sama, dan berkas di `/etc/sudoers.d` yang namanya memuat titik atau
    berakhiran `~` dilewati. Satu baris berisi dua perintah R91 lulus `visudo -cf` di host (berkas sementara, nama
    akun karangan). `visudo -cf` hanya memeriksa tata tulis: baris yang terpotong tetap lulus.

### 15.3 Rancangan (usulan penyusun) dan butir uji terbuka
Kuota:
- Sumber dan tempat token dibaca. `codex`: `tokens.access_token` dan `tokens.account_id` dari `~/.codex/auth.json`,
  hanya kalau `auth_mode` `chatgpt`. `claude`: dari dua tempat di temuan 2, dipakai yang `expiresAt`-nya terbaru
  (`expiresAt` dalam milidetik, T-24; nilai kosong = dicoba).
  U80 `quota.claudeConfigDir` (keputusan maintainer saat membangun, sesudah T-24; dicatat lewat PRD K26, bukan
  keputusan pemilik): kunci opsional berisi jalur mutlak atau berawalan `~/` ke folder config Claude Code yang
  bukan bawaan. Kalau diisi, kedua tempat itu berpindah: butir Keychain yang dicari bernama
  `Claude Code-credentials-` ditambah 8 hex pertama sha256 jalur mutlak folder itu tanpa `/` di akhir, dan
  `.credentials.json` dicari di folder itu. Tempat bawaan lalu tidak dibaca: satu mesin = satu tempat. Kosong =
  perilaku di atas. Aturan U67 (izin Keychain) dan U52 (tanpa refresh) berlaku sama. Validasi hanya memeriksa
  bentuk jalur; nilainya datang dari config pengguna sendiri, bukan dari luar. Batasnya: §15.6.
  `openrouter` (U49, disetujui pemilik lewat PRD K23): kunci dari Keychain layanan `io.github.sidekick` akun
  `openrouter-api-key`, disimpan lewat `sidekick quota set openrouter` dengan pola `telegram set`; tanpa kunci itu
  sumbernya tidak ada. GET `/api/v1/key` (HASIL-SPIKE; bentuk
  jawabannya belum dilihat, T-28). Sumber `9router` tidak dibangun (PRD K20; U50 gugur): tidak ada adaptor, tidak
  ada sandi dashboard di Keychain Sidekick, dan DB 9router tidak dibaca untuk kuota.
- U67 Keychain hanya atas permintaan pengguna (disetujui pemilik, PRD K23). Berkas dibaca otomatis. Adanya butir `Claude
  Code-credentials` dicek tanpa meminta isinya; isinya baru dibaca sesudah pengguna menekan tombol di app atau
  menjalankan `sidekick quota --keychain`, sehingga dialog macOS muncul saat diminta. Tombol itu menyalakan
  `quota.keychain`; sesudahnya pembacaan berkala ikut membaca butir itu. Sebelum itu sumbernya berkeadaan `permit`.
  Lewat ssh butir itu tidak pernah dibaca. Alasan: dialog sandi yang muncul sendiri dari proses latar tiap interval
  tidak bisa diterima. Teruji sebagian 02-12 (T-27): mengecek adanya butir tidak memunculkan dialog; membaca isinya
  belum diuji.
- `[USUL]` U52: token yang menurut `expiresAt` sudah lewat tidak dikirim; sumbernya langsung `login`. Jawaban 401
  atau 403 juga `login`. Tidak ada jalur refresh di kode (R73). Selisih di build dengan PRD AC44: §15.7 butir 3.
- `[USUL]` U60 Batas waktu: tiap adaptor = `cap 10 curl -sS -m 10 -K -` (`cli/sidekick:9`); alamat, header, dan
  token masuk lewat stdin seperti `tg`. Semua sumber jalan bersamaan. `watch` melepas `quota` ke latar seperti
  `clean` (`cli/sidekick:1327`), jadi siklusnya tidak menunggu (AC19).
- `[USUL]` U51 Cache dan interval: hasil tiap sumber membawa `checkedAt`. Selama umurnya di bawah `quota.minutes`
  (bawaan 5, paling kecil 5), `quota` mengembalikan isi berkas tanpa permintaan HTTP, siapa pun pemanggilnya.
  Sumber yang gagal dicoba lagi pada interval berikutnya, bukan lebih cepat; jawaban 429 menunda 6 interval. Nilai
  sukses terakhir dipertahankan bersama jamnya. Di build ada dua cache: per sumber dan per dokumen (§15.7 butir 2).
- `[USUL]` U66 Daftar izin field: dari jawaban provider hanya field BSD §9.2 yang diteruskan. Badan jawaban tidak
  ditulis ke berkas dan tidak dicatat.
- `[USUL]` U54 Pengumpulan: tiap mesin membaca loginnya sendiri (K18). App worker memanggil `sidekick quota --json`
  tiap `quota.minutes`, dari sesi layar. Host tidak pernah membaca atau menerima token worker: ia mengambil
  `~/.sidekick/quota.json` (di samping `running.json`, `cli/sidekick:181`, `450`) dengan satu ssh per
  interval (`reach`, `cli/sidekick:114`) dan menggabungkannya ke `machines[]`. App worker tidak jalan = isi worker itu
  menua dan ditandai umurnya.
- Tampil: `board.json.quota` dibaca app host (`app/Sources/Board.swift:19`–`28`) dan disajikan server web
  (`cli/web/server.rb:186`). U53 (PRD K23): salinan publik tanpa login tidak memuatnya (pola `cli/sidekick:1395`).
  `web.login` bawaannya mati (`cli/sidekick:1376`), jadi kuota di halaman web baru ada sesudah setelan itu
  dinyalakan. Tanpa `watch`, app host memanggil `quota --json` hanya selama tampilannya terlihat (pola
  `app/Sources/Model.swift:423`).
- `[USUL]` U59: satu ambang untuk tampilan dan Telegram. Tanda hampir habis muncul saat sisa satu jendela di bawah
  `quota.lowPct` (bawaan 10, angka pemilik di K20). Sejak PRD K30 warna angka dan batang tidak lagi mengikuti
  ambang ini (§17); ikon, teks hampir habis, dan pesan tetap.
- `[USUL]` U74 Notifikasi kuota (R88): dicek di host saat `watch` memasukkan kuota ke `board.json`. Yang dinilai
  hanya jendela dari mesin `ok` dan sumber `ok`; angka lama dari sumber `error` atau mesin `off` tidak memicu pesan.
  Sisa di bawah ambang → satu pesan kelas `fail` lewat `queue` (`cli/sidekick:1184`), berisi mesin, sumber, jendela,
  sisa, dan waktu reset. `state/watch/quota-low` menyimpan per mesin, sumber, dan jendela nilai `resetAt` saat pesan
  dikirim: sebelum jam itu lewat tidak ada pesan lagi untuk jendela itu, walau angkanya naik turun di sekitar ambang.
  Tanpa `resetAt`, atau dengan `resetAt` yang sudah lewat saat dibaca, jendela itu baru boleh memicu pesan lagi
  sesudah sisanya terbaca kembali di atas ambang. Habis (sisa 0) tidak mengirim pesan kedua. Pada pembacaan pertama
  sesudah dipasang, jendela yang sudah di bawah ambang ikut memicu satu pesan; pada spike 01-12 jendela 7 hari Codex
  di host sudah terpakai 100% (PRD §30.1).
  Dua mesin yang melaporkan sumber, jendela, dan `resetAt` yang sama digabung menjadi satu pesan yang menyebut
  keduanya: id akun tidak dibawa (U66), jadi hanya itu tanda bahwa keduanya login ke akun yang sama. Teruji
  sebagian 02-12 (T-30): `reset_at` sama persis di dua mesin untuk jendela yang sudah berjalan.
  `quota.lowPct` 0 mematikan pesan dan tanda. Kelas `fail` dipilih supaya pesan bertahan 24 jam di kotak keluar
  (temuan 21); waktu reset di dalamnya membuat pesan yang terlambat masih bisa dinilai. Skala `utilization` pada
  `claude` 0–100 (T-24, 02-12), sama dengan `usedPct`. Sumber yang hanya punya saldo (`openrouter`) tidak
  punya persen, jadi tidak memicu pesan.

Worker:
- U62 Terjaga (R77; disetujui pemilik, PRD K24): app mode worker memegang `caffeinate -s -w <pid app>` selama
  `worker.keepAwake` (bawaan false) menyala di config worker; mati bersama app. Batasnya: `-s` hanya berlaku saat
  charger terpasang (temuan 10); memakai baterai worker tidur seperti biasa. Tidak ada daemon, dan U62 sendiri
  tidak mengubah `pmset`. Kalimat tidak ada aturan sudo kedua (PRD K23) diganti PRD K25: jalan dengan sudo = U77;
  hubungan keduanya = U78. Sejak K31 (v1.3.5): penahan kedua selama ada job di baterai (U95, §18.3). Efek `caffeinate -s` saat lid tertutup belum terbukti (T-25). K33 (uji 05-12): di baterai terukur tidak menahan (§18.2 butir 21); saat dicolok tetap belum terukur.
- U77 Tidur worker (R89–R91). Pokoknya disetujui pemilik (PRD K25): setelan otomatis atau mati, `disablesleep`
  mengikuti saklar, tiga pengaman, satu aturan sudo. Cara kerja di bawah tetap rancangan penyusun.
  Bawaan (PRD K27, 03-12; mengganti bawaan K25): mati; DIGANTI di 1.3.1: menyala (§15.8 butir 2). Config tanpa kunci `worker.disableSleep` dibaca `false`;
  hanya `true` yang ditulis pengguna, lewat setelan app worker atau lewat config, yang membuat `awake` bekerja.
  Syarat di bawah lainnya tidak berubah.
  Pelaku = CLI di worker: `sidekick awake` memutuskan dan menerapkan sekali jalan. App worker memanggilnya tiap
  `pollSeconds`, dan memanggil `awake off` saat keluar dan saat setelan dipindah ke mati; untuk itu app butuh kait
  keluar (temuan 28). Logikanya di CLI supaya teruji dengan tiruan (IPD).
  Saklar sampai ke worker (temuan 26): host menulis `~/.sidekick/switch.json` berisi `on` atau `off` lewat ssh
  metrik yang sudah ada tiap siklus (temuan 27, pola `wput`, `cli/sidekick:181`); `switch off` menambah satu ssh
  sekali coba untuk menulis `off`. Umur berkas dihitung dari mtime di worker, jadi selisih jam dua mesin tidak
  berpengaruh.
  Nilai yang dimaui = 1 hanya kalau semuanya benar: `worker.disableSleep` true; berkas aturan ada; `switch.json`
  berisi `on` dan lebih muda dari 10 menit; baterai tidak sedang di bawah 20% tanpa charger (`pmset -g batt`).
  Selain itu 0. Sejak K31 (v1.3.5) ada syarat kelima, daya: tersambung listrik, atau ada job (U94, §18.3). `awake` membaca baris `SleepDisabled` dari `pmset -g` dan hanya memanggil
  `sudo -n /usr/bin/pmset -a disablesleep <nilai>` kalau berbeda, lalu membaca ulang; nilai yang tidak berubah →
  `reason` `failed`. Dengan setelan mati `awake` tidak pernah memanggil sudo. Tiap panggilan menulis
  `~/.sidekick/awake.json` (BSD §9.6).
  Batas 10 menit (`[USUL]`, angka penyusun) menutup tiga keadaan dengan satu aturan: saklar dimatikan saat worker
  tak terjangkau, laptop dibawa pergi tanpa mematikan saklar, dan host mati. Akibatnya `disablesleep` 1 hanya
  bertahan selama `watch` atau app host jalan.
  Pengaman baterai: siklus yang pertama melihat baterai lewat ambang hanya mencatat `reason` `battery`; pelepasan
  dijalankan siklus berikutnya, paling lama `pollSeconds` kemudian, supaya host sempat membacanya sebelum worker
  berlid tertutup tertidur. Worker tidak punya Telegram; pesannya dikirim host (U79).
  Sisa crash: tidak ada cek khusus saat app mulai. Siklus pertama memakai aturan yang sama, jadi `disablesleep` 1
  dengan saklar mati kembali ke 0 di situ.
  Aturan (R91): `/etc/sudoers.d/sidekick-awake`, satu baris, dua perintah persis, `NOPASSWD`, untuk satu akun
  (ditulis sebagai id angka).
  Tombol di app worker memasangnya lewat `osascript` `with administrator privileges` (pola Suhu di bawah): baris
  dari `sidekick awake rule` ditulis ke berkas sementara, diperiksa `visudo -cf`, dipasang milik root bermode 440,
  lalu diuji dengan `sudo -n` memasang nilai yang sedang berlaku; uji gagal → berkas dihapus lagi. Keamanannya:
  §15.4 butir 12.
- `[USUL]` U78 Hubungan dengan `worker.keepAwake` (U62); pilihan penyusun, diminta lewat PRD K25: tidak digabung.
  `worker.keepAwake` tetap jalan tanpa sudo: bawaan mati, berlaku selama app worker jalan (tidak mengikuti saklar),
  hanya saat dicolok. Alasan: menggabungkan berarti `caffeinate -s` ikut menyala secara bawaan lewat setelan
  otomatis, padahal K24 menyetujuinya dengan bawaan mati dan efeknya saat lid tertutup belum terbukti (T-25);
  desainer juga sudah memberi kata untuk setelan itu (DBD D-30). Keduanya menyala bersamaan tidak saling
  mengganggu. Pilihan yang tidak diambil: satu setelan yang jatuh ke `caffeinate -s` selama aturan belum dipasang.
  Kalau T-25 ulang menunjukkan `caffeinate -s` tidak menahan worker berlid tertutup, usul menghapus
  `worker.keepAwake` kembali ke pemilik.
  Catatan penyusun sesudah K27: setelan otomatis sendiri kini mati secara bawaan, jadi alasan pertama di atas
  (ikut menyala secara bawaan) gugur. Yang tersisa: efek saat lid tertutup belum terbukti (T-25) dan kata desainer
  sudah ada. Usul tidak digabung tetap, belum ditinjau pemilik.
- `[USUL]` U79 Butir `sleepDisabled` dan pesannya (R90): pembaca kesehatan (U61) membaca `SleepDisabled` langsung
  dari `pmset -g` di worker, jadi butir itu ada juga tanpa app worker, tanpa aturan, dan saat dipasang di luar
  Sidekick. `sleepAuto` = `awake.json` lebih muda dari 10 menit dan `reason`-nya `on`, atau `push` (catatan build
  03-12, U57). `sleepDisabled` true selalu
  masuk `warn[]` (PRD K25; DIGANTI di 1.3.2: hanya kalau `sleepAuto` false, §15.8 butir 5). Telegram untuk butir ini hanya dikirim kalau `sleepAuto` false; tanpa itu tiap saklar
  menyala mengirim satu pesan. Itu juga satu-satunya tanda untuk app worker yang mati selagi memegang (§15.6).
  Pelepasan karena baterai memakai kunci butir `battery` yang sudah ada (U56): host membaca `reason` `battery` di
  siklus status dan tidak menunggu pembaca kesehatan 5 menit. Kuncinya sama, jadi satu kejadian = satu pesan.
- `[USUL]` U63 Batas job (R78; bawaan 2 = K20): slot kedua dan seterusnya = symlink `state/lock/<nama>.<k>`; slot
  pertama tetap `state/lock/<nama>`. Nama worker tidak boleh memuat titik (`cli/sidekick:78`), jadi nama slot tidak
  bisa bertabrakan dengan nama worker lain. Kandidat diurutkan menurut jumlah slot terisi, lalu beban
  (`cli/sidekick:201`), supaya dua job yang datang bersamaan tetap jatuh ke worker berbeda (AC7 bagian pertama).
  `clean` dan `parity` memanggil `claim --exclusive`: kalau semua slot worker itu kosong dan tidak ada tiket yang
  menunggunya, ia mengambil semua slotnya; kalau tidak, keluar 1 seketika. Dengan begitu jaminan §13.1 tetap, job
  yang datang selama pembersihan antre di belakangnya, dan keduanya tidak menyalip antrean. `busy` di `status` tetap
  berarti ada slot terisi, bukan semua slot terisi, supaya pemicu `clean` di `watch` tidak berubah (temuan 24); penuh
  atau tidaknya dibaca dari `running` dan `maxJobs`. `state/running/<id>` mencatat slot yang dipegang job itu, supaya
  `release` melepas tepat slot itu juga saat dua job luar memakai `--pid` yang sama (sekarang kunci dilepas menurut
  pid, `cli/sidekick:363`). App harus mengenal `maxJobs` di rilis yang sama (temuan 16).
- `[USUL]` U71 Antre (R85, R87): `run` (dan `claim --wait`, U73) di host yang tidak langsung mendapat slot menulis
  tiket `state/queue/<urut>-<id>` (nama berawalan jam masuk, pola kotak keluar `cli/sidekick:1186`) berisi id, jenis,
  label, perintah, kandidat worker, jam masuk, dan pid penunggu. Aturan giliran, satu untuk semua: sebuah job boleh
  mengambil slot kosong di worker W kalau tidak ada tiket lebih tua yang kandidatnya memuat W. Job yang baru datang
  tunduk pada aturan yang sama, jadi ia tidak menyalip yang sudah menunggu. Penunggu ada di prosesnya sendiri dan
  mengecek tiap 2 dtk tanpa ssh (hanya membaca folder kunci dan tiket). Tiket milik pid mati dibuang oleh siapa pun
  yang membaca antrean; begitu juga tiket yang lebih tua dari batas tunggu ditambah satu menit, supaya tiket yatim
  yang pid-nya terpakai ulang proses lain tidak menahan giliran selamanya. Sesudah slot didapat: cek jangkauan
  seperti sekarang (`cli/sidekick:205`), tiket dihapus, baris mulai ditulis dengan `queuedAt` dan `waitMs`, dan jam
  mulai dihitung dari situ, jadi `durationMs` tidak memuat waktu tunggu (temuan 19). `status --json` membaca folder
  tiket menjadi `queue[]`; `watch` meneruskannya ke `board.json`, termasuk ke salinan publik: isinya sekelas dengan
  kartu Sedang kerja yang sudah ada di sana (label atau perintah, mesin, sejak). Dua tiket pada detik yang sama
  diurutkan menurut pid, bukan menurut siapa yang tiba dulu (jam bash 3.2 berresolusi satu detik,
  `cli/sidekick:309`).
- U72 Batas tunggu dan worker hilang (R86). Pokoknya disetujui pemilik (PRD K21): batas 60 menit, lalu `expired`
  dan satu Telegram tanpa jatuh ke host; worker mati selagi antre → `run` ke host. Cara kerjanya di bawah tetap
  rancangan penyusun. Tiap 30 dtk penunggu mengecek kandidatnya dengan `wstate` (`cli/sidekick:143`), jadi saklar
  yang dimatikan dan worker yang tak terjangkau ketahuan tanpa `watch`.
  Selama cek itu jalan penunggu tidak mengambil slot; kandidat yang tak terjangkau menahannya sampai 9 dtk per
  worker (tiga jalur, `ConnectTimeout` 3). Masih ada kandidat yang menyala → tetap antre, urutan tidak berubah.
  Tidak ada lagi → diperlakukan seperti job yang baru datang: `run` jalan di host bertanda `all-off` (perilaku
  v1.2), `claim --wait` keluar 1. Lebih lama dari `queue.waitMinutes` (bawaan 60, di atas job terlama di temuan 22;
  umur dihitung dari jam masuk di tiket) → perintah tidak dijalankan di mana pun: satu baris selesai berstatus
  `expired` (pola baris `rejected`, `cli/sidekick:262`), `run` keluar 4, `claim --wait` keluar 1. Status itu
  terhitung gagal (temuan 21), jadi satu pesan Telegram terkirim; teksnya tersendiri, bukan Job gagal. Di papan,
  baris selesai tanpa baris mulai menjadi kartu Macet bermesin host beralasan `failed` (`cli/sidekick:831`–`832`);
  untuk `expired` kartunya memakai alasan `expired` dan mesin yang ditunggu, supaya tidak terbaca sebagai job yang
  gagal di host. Penunggu yang dihentikan (Ctrl-C, batas waktu MCP) menghapus tiketnya lewat `trap`.
  `queue.waitMinutes` 0 = tanpa antre, persis v1.2.
- U73 `claim` tidak antre secara bawaan (disetujui pemilik, PRD K21; menggantikan usulan semula bahwa `claim` ikut
  antre, yang ditulis sebelum T-33): saat semua slot worker itu terisi `claim` keluar 1 seketika dan tidak menulis
  tiket, seperti v1.0 (`cli/sidekick:334`). `claim --wait` ikut antre dengan aturan U71 dan batas U72, berhenti
  kalau pid pemilik (`--pid`) mati, lalu mencetak id seperti biasa. Disetujui lewat PRD K22: `claim` tanpa
  `--wait` tunduk pada aturan giliran U71, jadi ia juga keluar 1 kalau slot yang kosong sedang ditunggu tiket lebih
  tua untuk worker itu. Tanpa itu `claim` yang datang dalam jeda cek penunggu (2 dtk, sampai 9 dtk selama cek
  kandidat) mengambil slot yang sudah menjadi giliran `run` yang antre. Bagi pemanggilnya hasilnya sama dengan
  worker penuh: keluar 1 seketika.
  `claim host` tidak berubah: host tidak punya kunci (`cli/sidekick:332`).
- Alat MCP `run` (temuan 20): `timeoutSeconds` tetap dihitung sejak panggilan, jadi waktu antre ikut terhitung;
  job yang terpotong selagi antre tidak pernah jalan. Deskripsi alat, teks `usage`, dan README diubah di rilis yang
  sama.
- `[USUL]` U61 Kesehatan (R79): satu skrip pembaca (pola `METRICS`, `cli/sidekick:389`) dijalankan lewat ssh tiap
  5 menit dengan cap waktu seperti `parity-at` (`cli/sidekick:1266`), tidak di siklus status 30 detik: sampel suhu
  saja makan 1 detik (temuan 12) dan §5 membatasi siklus status 2 detik. Isinya temuan 11 ditambah versi app
  Sidekick di worker. Hasil ke `state/health/<worker>.json`; lewat ambang (U56, disetujui pemilik lewat PRD K23:
  disk di bawah `clean.thresholdGB`, tekanan suhu Heavy ke atas, baterai di bawah 20% dan tidak dicolok, update
  otomatis menyala, restart sejak siklus lalu) → satu pesan lewat
  `queue` dengan kunci di `state/watch/problems` (`cli/sidekick:1242`), jadi tidak berulang. U76 (disetujui pemilik,
  PRD K24): tingkat Heavy hanya ada kalau pembaca suhu terpasang; dengan `thermal.source` `pmset`, `thermal` masuk
  `warn[]` saat `level` `warning`. Bentuk keluaran `pmset -g therm` saat ada peringatan belum pernah terlihat
  (temuan 11, T-31).
- Suhu (R82): kalau `/usr/local/sbin/sidekick-suhu` ada, pembaca menjalankan `sudo -n` untuk berkas itu saja; gagal
  atau tidak ada → `pmset -g therm`. Tombol app menjalankan pemasang yang sama dengan skrip RENCANA lewat `osascript`
  `with administrator privileges`; `SMAppService` ditunda sampai app bertanda tangan Developer ID (RENCANA).
- U64 Tertahan FileVault (R76; disetujui pemilik, PRD K24): worker yang tadinya `on`, sekarang menjawab ping tetapi
  ssh berkunci ditolak dengan `Permission denied`, dicatat dengan alasan `locked`, bukan `unreachable`, dan memicu
  satu pesan. Teruji 02-12 (T-26). Aturan yang dibangun berbeda dari kalimat ini di satu hal, yaitu ping (§15.7
  butir 7, `[USUL]`). Kata desainer untuk pesan ini (DBD §14) tidak menyebut restart atau FileVault.
  Jam restart tidak terbaca selama worker terkunci:
  jam di kartu dan di pesan = saat host pertama mencatat `locked` (BSD §9.3).
- U55 Update macOS (R74, R75; disetujui pemilik, PRD K23): pembaca melapor `autoUpdate`. Tombol hanya menjalankan
  `softwareupdate -l` di worker yang diam (cap 120 dtk) dan membuka panel Software Update di worker. Sidekick tidak
  memasang dan tidak me-restart (temuan 13, 14). Catatan build: membuka panel itu = verba baru
  `sidekick health settings <worker>` (BSD §9.7), dengan cara yang teruji di T-29; ia tidak mengubah setelan apa pun.
- U58 Statistik (R80; disetujui pemilik, PRD K23): dihitung dari `jobs.jsonl` saat diminta, tanpa berkas baru. Waktu
  host yang dihemat ditampilkan sebagai jumlah durasi job yang jalan di worker, dengan nama yang mengatakan itu;
  kata dihemat tidak dipakai. Rentangnya dibatasi `prune` (temuan 9).
- U57 App worker (R81; disetujui pemilik, PRD K23): versi app worker ikut dibaca pembaca kesehatan dan dibandingkan
  dengan `VERSION` host (`cli/sidekick:5`). `sidekick app push <worker>` menyalin bundel yang terpasang di host ke
  worker yang diam, atas klik pemilik (T-29). Tidak ada yang otomatis.
  Catatan build (pilihan maintainer; bagian menutup app `[USUL]`, karena K23 hanya menyetujui menyalin): bundel
  disalin ke `Sidekick.app.new`, bundel yang terpasang dipindah ke `Sidekick.app.old`, lalu yang baru dipindah ke
  tempatnya; semua slot worker dipegang selama itu (`claim --exclusive`, pola `clean`). Kalau app sedang jalan di
  worker, `app push` juga menutupnya lalu membukanya lagi; tanpa itu worker terus menjalankan versi lama sampai
  login ulang. App yang tidak sedang jalan tidak dibuka. Bundel lama hanya satu generasi: `Sidekick.app.old`
  ditimpa pada `app push` berikutnya. Mundur di worker: hapus `Sidekick.app`, kembalikan `Sidekick.app.old`.
  Temuan penyusun saat revisi K26: menutup app worker memanggil `awake off` (U77), jadi selama jeda tutup dan buka
  `disablesleep` kembali 0, dan worker berlid tertutup yang sedang dipegang Sidekick bisa tertidur di jeda itu.
  Diperbaiki maintainer 03-12 (`a2bd0dc`; dicocokkan penyusun dengan kode): sebelum menutup app, `app push` menaruh
  penanda `~/.sidekick/push` di worker. `awake off` yang menemukan penanda lebih muda dari 2 menit memakainya
  sekali (penandanya dihapus), tidak mengubah `disablesleep`, dan menulis `reason` `push` (BSD §9.6); `reason`
  itu dihitung sebagai dipegang Sidekick (`sleepAuto`, U79). Tanpa sudo baru dan tanpa `caffeinate`. Kalau app
  tidak jalan lagi dalam 10 dtk sesudah dibuka, `app push` sendiri menghapus penanda dan memanggil `awake off`
  dari bundel baru, jadi nilainya kembali 0. Penanda hanya berpengaruh kalau setelan menyala dan aturan terpasang.
  Menurut laporan build tiga cek tiruan lulus (nilai tertahan, app tidak kembali, `awake off` biasa). Belum diuji
  di worker sungguhan (T-29, T-35 butir (d)).
  Bacaan penyusun atas kode 1.3.0, tidak diuji saat ditulis; terjadi di worker 03-12 dan diganti di 1.3.2 (§15.8
  butir 4): jeda antara perintah tutup dan perintah buka tetap 2 dtk, dan tanda
  app sudah kembali = ada proses bernama Sidekick. App lama yang belum selesai keluar dalam 2 dtk itu terhitung
  sebagai sudah kembali, dan penandanya dihapus di akhir. Kalau sesudah itu tidak ada app yang jalan, hasilnya
  menurut urutan kait keluar app lama: kait sudah jalan → nilai 1 tertinggal sampai app dibuka lagi (batas yang
  sama dengan app yang mati tanpa kait keluar, §15.6); kait baru jalan sesudah penanda dihapus → `awake off` biasa,
  nilai 0, dan worker berlid tertutup tidur dengan app tertutup, seperti sebelum perbaikan. Apa yang dilakukan
  perintah buka terhadap app yang sedang keluar tidak diketahui penyusun.

Butir uji:
- SELESAI T-24 (02-12, maintainer bersama pemilik, uji kontrak): satu GET sukses ke endpoint Claude. Urutannya:
  (1) Token yang ada di kedua Mac dijawab 401: di host kedaluwarsa, di worker tidak sah (`expiresAt` 0).
  (2) Di kedua Mac Claude Code sehari-hari masuk lewat `apiKeyHelper` ke proksi lokal, bukan OAuth: status login
  CLI itu menyebut cara masuk `api_key_helper`, dan di host `settings.json` memuat kunci `apiKeyHelper` serta
  `env.ANTHROPIC_BASE_URL` beralamat mesin itu sendiri (dicek penyusun 02-12, nama kunci saja). Butir Keychain dan
  `.credentials.json` yang ada sisa login lama; login app desktop tersimpan terenkripsi dan bukan sumber. Akibatnya
  adaptor `claude` tidak punya token yang hidup di mesin pemilik. Itu PRD Q45; dijawab pemilik lewat K26: kuota
  Claude tidak ditampilkan di mesin pemilik.
  (3) Pemilik login OAuth di folder config terpisah → 200. Login itu tersimpan di Keychain sebagai butir bernama
  `Claude Code-credentials-<8 hex>` (8 hex = awal sha256 jalur folder config); tidak ada `.credentials.json` di
  folder itu; folder bawaan dan setelan proksi tidak berubah.
  Bentuk jawaban: `utilization` berskala 0–100 (ada juga `utilization_precise`); `resets_at` ISO 8601 UTC;
  `expiresAt` di kredensial = epoch milidetik. Pada akun uji `five_hour` null, `seven_day` terisi, dan
  `seven_day_<model>` null: jendela yang null dilewati. `limits[]` berisi `weekly_all` dan `weekly_scoped` (persen,
  tingkat, waktu reset); `extra_usage.is_enabled` false; banyak kunci lain bernilai null. U137 (payload 10-12):
  `five_hour` null, `seven_day_breakdown` objek tanpa `utilization`, dan `limits[]` berperingkat selalu ada —
  pemetaan jendela memakai `limits[]` lebih dulu (`percent_precise`, `scope.model.display_name`) dan hanya jatuh ke
  `five_hour`/`seven_day` bila `limits` kosong;  `seven_day_breakdown` diabaikan. Sebelum U137 pemetaan lama
  berhenti di `shape` pada payload seperti ini. Sisanya tidak diteruskan (U66). Belum terlihat: jendela 5 jam yang
  terisi, dan jawaban saat ditanya terlalu sering.
- U138 (antigravity, 10-12): bentuk jawaban `retrieveUserQuota` BELUM terlihat langsung — akun pemilik menjawab
  403 `SUBSCRIPTION_REQUIRED` (tier `free-tier` dinyatakan `UNSUPPORTED_CLIENT`: "migrate to the Antigravity suite").
  Pemetaan `buckets[].remainingFraction` diambil dari klien Cloud Code; verifikasi dengan akun berlisensi masih
  terbuka (T-59). `~/.gemini/oauth_creds.json` juga belum ada di Mac ini, jadi yang diuji baru jalur `login`.
  Masa berlaku (lanjutan uji, 02-12 malam; dasar K26): token akses login terpisah itu kedaluwarsa ±8 jam sesudah
  login. Sesudah lewat, perintah status login CLI itu dijalankan di folder config yang sama; ia tidak memanggil
  model. Hasilnya: masih tercatat masuk, dengan masa login ±4 minggu sejak login, tetapi `expiresAt` token akses
  tidak berubah dan GET kuota dijawab 401. Jadi token akses tidak diperbarui hanya karena CLI-nya ditanya. Tidak
  diuji: apakah satu panggilan model memperbaruinya. Akibatnya bagi login yang dibuat hanya supaya dibaca (U80):
  sumbernya `ok` ±8 jam, lalu `login` sampai CLI itu dipakai lagi di folder itu (§15.6).
- TERBUKA T-25 (maintainer dan pemilik, uji di worker). Dijalankan 02-12 dengan pemilik di depan worker dan
  TERGANGGU. Dicolok dengan lid tertutup 1,5 menit, lalu memakai baterai (semua kabel dicabut) dengan lid tertutup
  ±10 menit, 20 sampel: ssh dan ping menjawab terus, baterai tetap 80%. Tetapi `pmset -g` di worker menulis
  `SleepDisabled` 1, dipasang sebelumnya dengan sudo di luar Sidekick, dan satu app lain memegang penahan tidur
  karena diam. Jadi yang menahan worker adalah setelan itu, bukan `caffeinate -s`; efek `caffeinate -s` sendiri
  belum terbukti. Yang terbukti: `disablesleep` 1 menahan worker berlid tertutup, juga memakai baterai (dasar U77).
  Diulang dengan `disablesleep` 0 (mengubah setelan worker: izin pemilik; bisa bersama T-35): `caffeinate -s` saat
  dicolok dengan lid ditutup, 10 menit, lalu memakai baterai. Kalau tidak menahan: U78.
- SELESAI T-26 (02-12, maintainer dan pemilik, uji di worker): restart dengan FileVault menyala. Sebelum sandi
  diketik (±2,5 menit, 15 sampel): ping menjawab; ssh berkunci ditolak dengan
  `Permission denied (publickey,password,keyboard-interactive)`. Pada percobaan pertama saja ssh mencetak
  pemberitahuan bahwa sistem terkunci; sesudahnya tidak. Sesudah sandi diketik: ssh jalan, jam boot baru, kunci
  host sama, app Sidekick di worker mulai sendiri, `SleepDisabled` tetap 1. Teks galatnya sama persis dengan kunci
  ssh yang salah (dicoba dengan identitas yang tidak sah), jadi dari satu jawaban keduanya tidak terbedakan. Yang
  membedakan: worker tadinya `on` dengan kunci yang sama. Itu sudah syarat U64 (PRD K24), jadi U64 tetap; worker
  yang kuncinya salah sejak awal tidak pernah tercatat `locked` (§15.6). Catatan: sesudah sandi diketik, ping dari
  host tidak dijawab walau ssh jalan, jadi ping tidak bisa jadi syarat `on` (`cli/sidekick:121`); selama terkunci
  ping menjawab di semua sampel.
  Aturan `locked` yang dibangun dari hasil ini (cabang `v1.3`; selisihnya dengan U64 di §15.7 butir 7): worker
  pernah menjawab ssh dengan kunci yang sama, dan sekarang ssh ditolak dengan `Permission denied` atau dengan
  pemberitahuan sistem terkunci, di jalur mana pun. Ping tidak dipakai. Pemberitahuan itu hanya tanda tambahan,
  karena tidak selalu muncul. Yang tersisa: mengulang restart pada build yang memuat aturan ini (IPD T53); uji
  02-12 mengamati ssh dan ping langsung, bukan lewat Sidekick.
- SEBAGIAN T-27 (02-12, maintainer, uji): mengecek adanya butir `Claude Code-credentials` tanpa meminta isinya
  (`security find-generic-password -s`, tanpa `-w`) keluar 0 tanpa dialog, di host dari sesi agen dan di
  worker lewat ssh; butir tidak ada → 44, sama dengan tiruan tes (`cli/tests/fake-bin/security:6`). Temuan T-24:
  nama butir bisa berakhiran `-<8 hex>`, jadi cek nama persis tidak menemukan login di folder config bukan bawaan;
  untuk itu ada U80. Belum (butuh pemilik di depan layar): membaca isinya dari CLI anak app, dari Terminal, dari `watch`,
  dan lewat ssh; dialog muncul atau tidak dan atas nama proses apa; kode keluar `security` untuk ditolak dan tanpa
  sesi layar; apakah izin menetap sesudah app diperbarui. U67 sudah disetujui (PRD K23); kalau macOS tidak
  berperilaku seperti yang diandaikan U67, hasilnya kembali ke pemilik.
- TERBUKA T-28 (maintainer, uji; butuh kunci dari pemilik): bentuk jawaban OpenRouter `/api/v1/key`.
- SEBAGIAN T-29 (02-12, maintainer, uji): bundel bertanda tangan ad-hoc disalin ke folder sementara di worker lewat
  rsync: `codesign --verify --deep --strict` lulus dan tidak ada karantina; `spctl` menolaknya, sama seperti bundel
  yang terpasang sekarang (ad-hoc). Worker punya sesi layar. Salinan uji dihapus. Panel Software Update lewat ssh:
  `open "x-apple.systempreferences:com.apple.Software-Update-Settings.extension"` keluar 0 dan panelnya terbuka di
  layar worker. Belum: menyalin ke tempat terpasangnya selagi app jalan, app terbuka lagi di sesi layar worker
  sesudah ditutup `app push` (U57), penanda `~/.sidekick/push` dengan `disablesleep` sedang 1 (U57), tanda tangan
  bundel sesudah dipindah, dan tombol Buka Pengaturan Sistem dari
  kartu worker. Semuanya butuh build v1.3 terpasang di kedua Mac.
- SEBAGIAN T-30 (02-12, maintainer, amati): Codex menjawab 200 di kedua Mac. `reset_at` jendela 7 hari sama persis
  di keduanya; `reset_at` jendela 5 jam berbeda 2 dtk, karena jendela itu belum mulai (`used_percent` 0) dan
  resetnya dihitung dari saat ditanya. Jadi tanda akun sama di U74 berlaku untuk jendela yang sudah berjalan, dan
  hanya jendela seperti itu yang bisa berada di bawah ambang. Lipatan tampilan (DBD D-25) butuh kelonggaran untuk
  jendela yang belum mulai. Field lain yang terlihat dan tidak diteruskan (U66): `rate_limit.allowed`,
  `reset_after_seconds`, `credits.has_credits`, `credits.unlimited`, `credits.overage_limit_reached`, dan perkiraan
  jumlah pesan. Belum: jawaban saat token kedaluwarsa dan saat ditanya terlalu sering.
- SEBAGIAN T-31 (02-12, maintainer, amati): `pmset -g therm` di kedua Mac hanya mencetak tiga baris tanpa
  peringatan; keluaran saat macOS memperlambat mesin belum terlihat. Aturan yang dibangun karena itu (`[USUL]`,
  §15.7 butir 8): keluaran normal = hanya baris yang menyatakan tidak ada yang tercatat; baris lain apa pun =
  `level` `warning` (U76, PRD K24). Kunci update otomatis di kedua Mac (macOS 27.2.1): `AutomaticCheckEnabled` tidak ada,
  `AutomaticDownload` 0, `AutomaticallyInstallMacOSUpdates` 0. Jadi kunci yang tidak ada juga terjadi di mesin yang
  setelannya pernah diubah; arti `AutomaticallyInstallMacOSUpdates` yang tidak ada di mesin yang belum pernah
  diubah belum dilihat. Bacaan worker ini tidak sama dengan RENCANA 30-11, yang mencatat update otomatis menyala
  di worker (PRD §30.1); sebabnya belum dicari: setelannya diubah sesudah itu, atau RENCANA membaca tanda lain.
  Sampai jelas, peringatan R74 di worker pemilik tidak akan muncul.
- SELESAI T-32 (03-12; hasil di §15.8). Rancangan semula (maintainer dan pemilik, ukur di worker): dua job bersamaan (`maxJobs` 2, K20), yaitu satu job CI
  dan satu `run`; dua job CI bersamaan tidak terjadi dari pemanggil yang ada (T-33). Dicatat: beban,
  memori bebas, tekanan suhu dari pembaca yang terpasang, dan lama tiap job dibanding median 118 dtk (temuan 22).
  Belum pernah terjadi (temuan 25). Hasilnya tidak mengubah keputusan pemilik; ia menentukan apakah `maxJobs` 2
  layak jadi bawaan untuk pengguna lain dan apakah ambang U56 perlu digeser.
- SELESAI T-33 (01-12, maintainer, baca-saja di luar repo): pemanggil `claim` di host hanya satu, yaitu supervisor
  runner CI. Ia memanggil `claim <worker> --label … --quiet --pid <pid>` dengan batas waktu 60 dtk. Keluar 0 dan id
  → job CI jalan di worker. Keluar 1 → job CI jalan di host. Batas waktu lewat atau galat → ia jatuh ke kunci
  berkas lama `state/lock/<worker>` (symlink berisi pid); nama itu = slot pertama di U63, jadi jalur itu tetap
  terbaca sebagai satu slot terisi. Supervisor memproses satu job CI sekali jalan, jadi CI sendiri tidak pernah
  butuh dua slot. Kalau `claim` antre secara bawaan: `claim` terpotong sesudah 60 dtk dan job CI tetap berakhir di
  host, hanya 60 dtk lebih lambat; selama menunggu supervisor tidak mengambil job lain; tiket antrenya tertinggal
  tanpa pemilik sampai pembaca berikutnya membuangnya (U71). Hasil: U73 diganti, `claim` tidak antre (PRD K21). Job
  CI mendapat manfaat K20 lewat slot kedua: ia jalan di worker selagi worker memegang satu `run`.
- BERJALAN T-34 sejak 03-12 23:43 (§15.8). Rancangan (maintainer, ukur di mesin pemilik; PRD K22): dua minggu sejak `maxJobs` 2 menyala (IPD U68 langkah
  7; titik mulai itu tafsiran penyusun), berapa bagian job `claim` yang jatuh ke host karena worker penuh. Ambang
  tinjau ulang: lebih dari 10%. Di atas ambang ada dua opsi untuk ditinjau, belum dipilih: `maxJobs` 3 bila memori
  worker cukup (angka T-32), lalu supervisor CI memakai `claim --wait` dengan batas di bawah 60 dtk. Temuan
  penyusun (dibaca 01-12 23:50): baris `all-busy` yang disebut K22 hanya ditulis `run` (`cli/sidekick:209`, `285`)
  dan tidak ditulis lagi selama antre menyala (BSD §9.6). `claim` yang ditolak tidak menulis apa pun
  (`cli/sidekick:334`, `46`), dan tidak ada job berlabel CI yang tercatat jalan di host: 8 baris `all-busy` yang ada
  semuanya `run`, dan dari 3 `claim` bermesin host tidak satu pun berlabel CI. Jadi dari log tidak terbedakan antara
  job CI tidak pernah jatuh ke host dan jatuh tanpa tercatat; yang ada hanya penyebutnya, `claim` yang diterima.
  U75 (disetujui pemilik, PRD K24): `claim` tanpa `--exclusive` yang keluar 1 karena penuh atau karena giliran
  `run` menambah satu baris ke `state/claim-busy.log` (jam, worker, alasan, label); tidak ke `jobs.jsonl`, karena
  app membaca tiap id di berkas itu sebagai satu job di Riwayat (`app/Sources/Model.swift:148`–`168`). Berkas itu
  sumber angka T-34 dan T58; log supervisor CI tidak dipakai. Bagian yang diukur = `claim` ditolak dibagi
  ditolak ditambah diterima, untuk label job CI. Dibaca tiap minggu: `jobs.jsonl` dipangkas ke 2000 baris terakhir
  saat melewati 1 MB (`cli/sidekick:230`), dan pada 01-12 ia bertambah 290 baris.
- SEBAGIAN T-35 (dijalankan 03-12; hasil dan sisanya di §15.8). Rancangan semula (maintainer dan pemilik, uji di worker; mengubah setelan worker = izin pemilik; PRD K25): (a) bentuk
  `pmset -g` saat `disablesleep` 0: baris `SleepDisabled` bernilai 0 atau tidak ada (temuan 29); (b) dengan aturan
  R91 terpasang (ditulis dengan `#<uid>`): dua argv itu jalan tanpa sandi lewat `sudo -n`, dan `pmset` dengan argumen lain, argumen tambahan,
  atau `-b` ditolak; (c) batal di jendela sandi → tidak ada berkas, dan baris yang diubah satu huruf ditolak pemasang; (d) lid ditutup 10 menit dengan nilai 1 lalu 0,
  dicolok dan memakai baterai, supaya terlihat nilai 0 memang mengembalikan tidur; (e) kait keluar app: Keluar dari
  menu, logout, mematikan Mac, dan paksa keluar (yang terakhir diperkirakan tidak melepas); (f) nilai sesudah
  restart (terlihat di T-26: tetap 1). Syarat rilis yang ditulis di sini sejak K25 (sampai (a) dan (b) lulus, U77
  tidak dirilis) DIGANTI PRD K27 (03-12): U77 ikut dirilis di v1.3 dalam keadaan mati secara bawaan. Butir ini
  tetap TERBUKA seluruhnya dan menjadi syarat sebelum bawaan itu dinyalakan di rilis berikutnya. Sampai itu
  pengguna yang menyalakan setelannya sendiri memakai jalan yang baru lulus dengan tiruan; tiruan tidak mengganti
  butir ini. Butir (d) kini juga memuat `app push` selagi nilai 1 (U57). Sampai (a) terlihat, baris `SleepDisabled` yang
  tidak ada dibaca sebagai 0 (§15.7 butir 9).

### 15.4 Keamanan
1. Token login CLI hanya hidup di memori proses adaptor: dibaca dari berkas atau Keychain, dikirim ke `curl` lewat
   stdin, lalu dibuang. Tidak pernah ada di argv, env, log, `state/`, `~/.sidekick/`, `board.json`, jawaban server
   web, pesan Telegram, atau pesan galat (AC46).
2. Tiap token hanya dikirim ke host penerbitnya, yang dipatok di kode per sumber; pengalihan HTTP tidak diikuti.
   Alamat pengganti `SIDEKICK_QUOTA_API_<SUMBER>` hanya untuk tes (pola `SIDEKICK_TELEGRAM_API`,
   `cli/sidekick:1151`) dan hanya bisa dipasang akun yang sama.
3. Hanya GET. Tidak ada refresh, tidak ada tulisan ke `~/.codex`, `~/.claude`, atau Keychain app lain (AC47).
4. Tambahan atas §4: Sidekick sekarang membaca rahasia milik alat lain. Yang disimpannya tetap hanya miliknya
   sendiri: token Telegram dan, kalau diisi, kunci OpenRouter.
5. Jawaban provider tak tepercaya: diurai `jq`, field di luar daftar izin dibuang, teks ditulis sebagai teks (§10
   butir 1). Email dan id akun tidak diteruskan dan tidak disimpan.
6. Antar-mesin hanya hasil yang berpindah. Berkas hasil bermode 600.
7. Skrip suhu: satu dari dua perintah yang dijalankan Sidekick lewat `sudo` (yang kedua: butir 12), selalu
   `sudo -n`, jalur mutlak, tanpa
   argumen. Proses mana pun milik akun itu bisa menjalankannya; keluarannya hanya angka suhu dan daya. `[USUL]` U65:
   pemasang menolak kalau `/usr/local/sbin` atau berkasnya bukan milik root atau bisa ditulis selain root, karena
   berkas yang bisa diganti pengguna di balik aturan `NOPASSWD` = root tanpa sandi (dibangun maintainer 03-12,
   §15.7 butir 11; tanda `[USUL]` tetap sampai ditinjau pemilik). `clean` tetap hanya memakai
   `sudo -n true` untuk menolak jalan saat ada sesi sudo aktif (`cli/sidekick:645`).
8. Tombol aktifkan suhu meminta sandi admin lewat jendela macOS; Sidekick tidak melihat dan tidak menyimpan sandinya.
9. `health`, `stats`, dan pemeriksaan update tidak mengubah setelan worker. Yang ditulis host ke worker: `app push`,
   atas klik pemilik, dan berkas keadaan saklar `~/.sidekick/switch.json` (U77), yang isinya hanya `on` atau `off`.
   `disablesleep` hanya diubah CLI di worker itu sendiri (butir 12); host tidak pernah menjalankan `sudo` di worker.
10. Pesan Telegram kuota (R88) hanya memuat nama mesin, nama sumber, nama jendela, persen sisa, dan waktu reset:
    semuanya sudah ada di `board.json`. Token, email, id akun, dan nama paket tidak ikut.
11. Tiket antre memuat perintah apa adanya, sama seperti `state/running/<id>` dan `jobs.jsonl`; tidak ada rahasia
    baru yang disimpan. Isi tiket tidak pernah dijalankan: perintah tetap dijalankan proses penunggunya sendiri, jadi
    menulis berkas ke `state/queue/` tidak bisa memulai job.
12. Aturan tidur worker (R91, U77; PRD K25), aturan `NOPASSWD` kedua sesudah skrip suhu:
    - Isi: satu baris, `#<uid> ALL=(root) NOPASSWD: /usr/bin/pmset -a disablesleep 0, /usr/bin/pmset -a disablesleep 1`.
      Jalur mutlak, argumen lengkap, tanpa wildcard. `sudo` mencocokkan argumen persis (temuan 30), jadi `pmset`
      dengan argumen lain (jadwal, hibernasi, `-b`, `-c`) tetap meminta sandi. Dua argv itu tidak memuat jalur
      berkas atau teks dari pengguna.
    - Biner: `/usr/bin/pmset` milik root dan dilindungi sistem (temuan 30), jadi syarat U65 (berkas di balik
      `NOPASSWD` tidak boleh bisa ditulis pengguna) terpenuhi tanpa cek pemasang. Sejak 03-12 pemasang aturan ini
      juga menjalankan cek U65 atas folder tempat ia menulis (§15.7 butir 11).
    - Yang didapat proses mana pun milik akun itu, termasuk sesi ssh dari host: memasang `disablesleep` 0 atau 1
      tanpa sandi. Akibat terburuk: Mac tetap bangun saat lid ditutup (panas, baterai habis), atau tidur saat tidak
      dimaui. Bukan akses ke data dan bukan root umum. Butir `sleepDisabled` (U79) membuat nilai 1 terlihat, siapa
      pun yang memasangnya.
    - Pemasangan: hanya atas klik pemilik di app worker, lewat jendela sandi admin macOS (butir 8). Yang menyeberang
      ke proses root hanya satu baris dari `sidekick awake rule`. Proses root memasangnya hanya kalau baris itu
      cocok persis dengan pola tetap: `#`, angka saja, lalu sisa baris yang sama huruf demi huruf. Jadi tidak ada
      teks bebas yang masuk ke berkas sudoers. Akun ditulis sebagai `#<uid>`, bukan nama:
      nama akun bisa bertabrakan dengan kata kunci sudoers (`ALL`) atau awalan bermakna (`%`, `+`); angka tidak.
      Bentuk `#<uid>` lulus `visudo -cf` di host; bahwa `sudo` mencocokkannya di macOS belum diuji (T-35).
      Bagian yang jalan sebagai root = potongan skrip tetap di dalam app, bukan jalur ke berkas yang bisa ditulis
      pengguna. `visudo -cf` hanya memeriksa tata tulis (temuan 30); yang menjamin isinya adalah pola tetap itu.
      Berkas sementara dibuat proses root di folder milik root, bukan di folder sementara pengguna, supaya isinya
      tidak bisa ditukar di antara cek dan pasang. Hasil: milik root, mode 440, nama tanpa titik (temuan 30).
    - Pemakaian: Sidekick hanya memanggil dua argv itu, selalu `sudo -n`, dari `sidekick awake` di worker. Ada
      tidaknya berkas aturan hanya menentukan `awake` mencoba atau tidak; yang memberi izin tetap `sudo` sendiri,
      jadi jalur pengganti untuk tes (`SIDEKICK_AWAKE_RULE`) tidak memberi hak apa pun. Semua
      keadaan ragu berakhir di 0: berkas saklar tidak ada atau tua, `pmset -g batt` gagal, setelan tidak terbaca.
      Tes tidak pernah menjalankan `pmset` asli (IPD).
    - Mundur: `sudo rm /etc/sudoers.d/sidekick-awake`; sesudah itu `awake` hanya melapor. Mencopot app tidak
      menghapus aturan dan tidak mengembalikan `disablesleep` (IPD, jalan mundur).

### 15.5 Dampak bila endpoint berubah (PRD Q27: risiko diterima pemilik, K20)
- Bentuk berubah: adaptor mengecek field yang ia pakai; tidak cocok → sumber itu `error` dengan alasan `shape`,
  nilai sukses terakhir tetap tampil dengan jamnya. Sumber lain, papan, dan job tidak terpengaruh.
- Endpoint ditutup atau menolak: `error` atau `login`. Memperbaikinya butuh rilis Sidekick; sementara itu sumbernya
  bisa dimatikan lewat `quota.exclude[]`, atau semuanya lewat `quota.auto` `false`.
- Sidekick menambah paling banyak satu GET per sumber per mesin per `quota.minutes`. Akibatnya bagi akun di sisi
  provider tidak diketahui; risiko itu yang diterima pemilik (K20).
- Sumber yang `error` atau `login` tidak mengirim pesan kuota (U74). Kalau endpoint berubah, peringatan R88 untuk
  sumber itu berhenti tanpa kabar di Telegram; yang terlihat hanya keadaannya di tampilan.
- Uji kontrak (IPD) diulang dengan tangan sebelum tiap rilis dan saat ada laporan angka yang janggal.

### 15.6 Batasan v1.3
- Kuota hanya untuk akun yang login di CLI pada mesin itu. Akun yang hanya ada di 9router tidak tampil: sumber
  `9router` tidak dibangun (PRD K20).
- Antrean hidup di proses penunggunya. Pemanggil yang mati, host yang restart, atau batas waktu pemanggil (alat MCP
  `run`, pemanggil `claim --wait`) = job itu keluar dari antrean dan tidak dilanjutkan. Tidak ada prioritas dan
  tidak ada pembatalan dari app atau web; membatalkan = menghentikan proses pemanggilnya.
- Job CI tidak antre (PRD K21). Saat kedua slot worker terisi, `claim` keluar 1 dan pemanggilnya menjalankan job CI
  di host, seperti v1.2. Jadi G17 hanya berlaku untuk `run`; pada bacaan temuan 17, 245 dari 274 job masuk lewat
  `claim`. Batasan ini diterima pemilik untuk sementara (PRD K22) dan diukur dua minggu (T-34).
- Batas job hanya untuk worker. Host tidak punya kunci, jadi job yang jatuh ke host karena semua worker mati tidak
  dibatasi dan tidak antre. Akibat U72: kalau satu-satunya worker yang menyala hilang selagi beberapa `run` antre,
  semuanya jatuh ke host dalam satu cek (30 dtk), dan satu cek jangkauan yang gagal sudah cukup untuk itu. Perilaku
  ini bagian dari U72 yang disetujui (PRD K21).
- Pesan kuota hampir habis paling cepat terkirim satu interval `quota.minutes` sesudah provider melaporkannya, dan
  tidak terkirim selama `watch` atau Telegram mati lebih dari 24 jam (temuan 21). Tanpa Telegram yang disetel, kuota
  hampir habis hanya tampil sebagai tanda di app dan web; notifikasi macOS tidak ditambahkan (K20 menyebut Telegram).
- Kuota worker bergantung pada app worker yang jalan di sesi layar (U54).
- Angka provider tampil apa adanya. Sidekick tidak menghitung sendiri dan tidak memperkirakan kapan habis.
- Host tidak punya kartu kesehatan di v1.3. Tanpa skrip suhu, yang terbaca hanya tanda perlambatan macOS.
- Statistik hanya sejauh isi `jobs.jsonl` sesudah `prune`.
- `quota`, `health`, dan `stats` berhenti dengan exit 1 tanpa `/usr/bin/jq`, jadi butuh macOS 15 ke atas (§12).
  `quota` jalan di tiap mesin, jadi syarat itu kini berlaku juga untuk worker: di worker bermacOS 14 job tetap jalan
  seperti v1.2, tetapi kuotanya tidak terbaca. Dibaca penyusun di kode cabang `v1.3`; tidak diuji di macOS 14.
- Sumber `claude` hanya membaca login OAuth Claude Code: di tempat bawaannya, atau di folder yang ditunjuk
  `quota.claudeConfigDir` (U80). Mesin yang Claude Code-nya masuk lewat `apiKeyHelper` atau kunci API tidak punya
  sumber itu; begitu keadaan kedua Mac pemilik (T-24), dan di sana sumbernya dimatikan (PRD K26).
- `quota.claudeConfigDir` (U80) tidak memperpanjang apa pun: token akses di folder itu kedaluwarsa ±8 jam sesudah
  login (T-24) dan Sidekick tidak memperbaruinya (R73). Andaian yang belum diuji: selama CLI itu dipakai bekerja,
  CLI sendiri yang memperbarui tokennya. Untuk login yang dibuat hanya supaya dibaca, sumbernya `login` hampir
  sepanjang waktu. Rumus
  nama butir Keychain diamati pada satu versi Claude Code (T-24) dan tidak terdokumentasi; kalau berubah, sumbernya
  tidak ditemukan dan tidak tampil. Kunci itu tidak punya isian di app: diubah lewat `config set`.
- Tidur worker (U77). Dua kalimat pertama butir ini DIGANTI di 1.3.1 (§15.8 butir 2: bawaan menyala, pilihan mati
  tertulis `false`, dan jalannya sudah dijalankan di satu worker). Bawaannya mati (PRD K27): di rilis v1.3 worker berlid tertutup tidur seperti di v1.2 sampai
  pengguna menyalakan setelannya dan memasang aturan. Jalan itu baru lulus dengan tiruan (T-35 terbuka).
  Yang membedakan sengaja mati dari belum pernah disetel tidak ada: app hanya menulis kunci itu saat nilainya
  `true`, dan config yang memuat `false` tertulis kehilangan kunci itu pada simpan berikutnya dari app. Kalau
  bawaan kelak dinyalakan, pilihan mati pengguna seperti itu ikut berubah; cara mencegahnya belum dirancang.
  `disablesleep` 1 hanya bertahan selama host menulis keadaan saklar, jadi selama `watch` atau
  app host jalan. Saklar dimatikan saat worker tak terjangkau, atau host mati: pelepasan paling lama 10 menit
  kemudian. App worker yang mati tanpa kait keluar (crash, paksa keluar) meninggalkan nilai 1 dan pengaman baterai
  tidak jalan sampai app mulai lagi; host hanya memperingatkan (U79) dan tidak melepas dari jauh. Nilai itu
  bertahan sesudah restart (T-26); worker yang tertahan di layar sandi tidak bisa melepasnya. Sisa crash tidak
  terbedakan dari nilai yang dipasang pengguna sendiri: dengan setelan otomatis dan aturan terpasang keduanya
  dikembalikan ke 0 saat saklar mati. Dengan setelan mati (bawaan) Sidekick tidak menyentuh nilai itu sama sekali,
  jadi nilai 1 yang dipasang di luar Sidekick tetap 1 dan hanya dilaporkan (U79).
- Melepas `disablesleep` selagi lid tertutup = worker tidur. Job yang sedang jalan di sana terputus dan tercatat
  `interrupted` (`cli/sidekick:300`), baik karena saklar dimatikan maupun karena pengaman baterai. Sidekick sendiri
  tetap tidak menghentikan job saat saklar dimatikan (AFD A39); sebelum K25 worker berlid tertutup memang tidur.
- Pesan pelepasan karena baterai tidak dijamin: worker mengumumkannya satu siklus sebelum melepas, dan host yang
  tidak membaca dalam jeda itu (`pollSeconds` host lebih panjang, atau host mati) tidak mengirimnya. Yang tetap
  terkirim: pesan worker tak terjangkau (R25) begitu worker tidur. Kalau ini terjadi di pemakaian, worker perlu
  menyimpan jam pelepasan terakhir untuk dibaca host belakangan.
- `locked` (U64) hanya untuk worker yang tadinya `on` dengan kunci yang sama. Kunci ssh yang salah sejak awal
  memberi galat yang sama persis (T-26) dan tetap tercatat tak terjangkau. Sebaliknya, kunci yang dicabut atau
  diganti di worker sesudah pernah berhasil terbaca `locked`, bukan tak terjangkau: tanpa riwayat lain keduanya
  tidak terbedakan. Aturan untuk melupakan riwayat itu belum ada; kalau perlu, itu keputusan pemilik.

### 15.7 Catatan build v1.3 (pilihan maintainer dan selisih dengan dokumen; bukan keputusan pemilik)
Dasar saat revisi K26: cabang `v1.3`, ujung `f8619a0` (dicek 03-12 01:48 WITA), belum digabung. Keadaan saat revisi
K27 (dicek 03-12 09:26 WITA): cabang itu digabung ke `main` pada `8c2cbad`, termasuk perbaikan `a2bd0dc` (butir
10, 11, dan U57); satu commit sesudahnya, `72e3c5a` (bawaan K27, butir 16), belum digabung. Versi masih 1.2.0 dan
belum ada tag v1.3.0. Sumber: laporan tiap batch build dan satu audit (di luar repo), dicocokkan penyusun dengan kode CLI dan
tesnya pada `3e327f2` (dibaca, tidak dijalankan), lalu dengan selisih `a2bd0dc` dan `72e3c5a`. Empat commit di antaranya =
dokumentasi pengguna (`8bfe413`) dan perbaikan app serta web dari review desainer (DBD §14); dari keempatnya
penyusun hanya membaca laporan dan daftar berkasnya. Keluaran tes sesudah `a2bd0dc` memuat 392 baris lulus dan nol
gagal (dihitung penyusun dari berkas keluaran di luar repo; tes tidak dijalankan penyusun) dan build app lulus
dengan selftest; laporan `72e3c5a` menyebut semua tes lulus tanpa angka.
Butir yang mengubah perilaku yang dijanjikan dokumen bertanda `[USUL]` dan belum ditinjau pemilik; sisanya pilihan
yang tidak mengubah janji, dicatat supaya dokumen dan kode tidak berselisih diam-diam.
1. Antrean dan slot. Nama tiket = jam masuk 10 digit, pid 5 digit, lalu id; umur dibaca dari mtime tiket.
   `state/running/<id>` menambah `slot`. Baris `expired` menambah `workers` (dipakai kartu Macet).
   `claim --wait` yang kedaluwarsa juga menulis baris `expired`, jadi ikut tampil dan ikut memicu satu pesan (R86).
   `state/claim-busy.log` berpemisah TAB; `claim --exclusive` yang ditolak tidak dicatat di sana. Cek jangkauan
   selagi antre: tiap 15 cek, yaitu 30 dtk pada jeda 2 dtk (U72). Slot memakai kunci yang sama dengan v1.0, jadi
   balapan lamanya ikut: dua proses yang membersihkan kunci basi bersamaan bisa sama-sama menang (ditandai di kode;
   butuh job yang mati tak wajar lebih dulu).
2. Cache kuota dua lapis: per sumber (`checkedAt`) dan per dokumen (`ts`). Itu menyelesaikan selisih U51 (sumber
   gagal dicoba lagi pada interval berikut) dengan BSD §9.7 (di bawah `quota.minutes`: isi berkas). Dua `quota`
   dalam detik yang sama bisa sama-sama lolos cache: satu GET lebih, ditandai di kode.
3. `[USUL]` `permit` mendahului `login` (selisih dengan PRD AC44). Butir Keychain ada, isinya belum boleh dibaca,
   dan berkas tidak memberi token yang berlaku → `permit`, juga kalau berkasnya ada tetapi kedaluwarsa. Alasan
   maintainer: tanpa membaca butir itu tidak diketahui apakah isinya masih berlaku. Akibat bagi pengguna: tombol
   izin bisa muncul untuk butir yang ternyata juga kedaluwarsa; sesudah diizinkan keadaannya menjadi `login`.
4. Berkas kuota: host menulis dokumen penuh, worker `{ts, sources}` bermode 600. `expiresAt` di atas 1e11 dibaca
   sebagai milidetik (T-24); kosong = dicoba. `watch` mencatat jam baca terakhir di `state/watch/quota-at`.
   `quota set openrouter` menguji kunci ke provider dulu, baru menyimpannya. Lewat ssh isi Keychain tidak pernah
   dibaca, juga dengan `quota.keychain` menyala (U67).
5. Kesehatan. `checkedAt` untuk `off` dan `locked` = jam data terakhir; untuk `failed` = jam percobaan, dengan nilai
   dari pembacaan terakhir. Riwayat pernah menjawab ssh disimpan di `state/health/<worker>.seen`; bentuk
   `state/switch` tidak diubah. `health` memanggil `wstate`, jadi ia memperbarui `state/switch` di host dan menambah
   satu ssh per worker per pembacaan. `stats.since` = job tertua di berkas, mesin apa pun. Interval 5 menit tetap,
   tanpa kunci config; teks app menulis angka 5 itu. Jumlah inti (DBD §14) belum dibawa CLI. Dari pembaca suhu
   diambil baris tingkat tekanan dan baris daya CPU; daya dalam mW dibagi 1000, dan angka tanpa satuan dianggap W
   (ditandai di kode). Bentuk baris itu diambil dari pemasang RENCANA; skripnya terpasang di worker pemilik (temuan
   12), tetapi pengurai di build baru diuji dengan tiruan, belum terhadap keluaran skrip aslinya.
6. Audit atas batch kesehatan menemukan tiga galat dan memperbaikinya di cabang: `reach` hanya menyimpan galat
   jalur terakhir, sehingga di layar FileVault galat VPN menutupi penolakan di LAN dan worker tercatat tak
   terjangkau (sekarang galat semua jalur dikumpulkan); kunci `<worker>:locked` dibuat dua sumber dan bisa hidup
   sesudah sandi diketik (sekarang hanya dari status); `keepAwake` selalu true karena pencarinya menemukan dirinya
   sendiri.
7. `[USUL]` `locked` tanpa ping (selisih dengan U64 dan PRD AC51, yang menyebut menjawab ping). Yang dibangun:
   pernah menjawab ssh dengan kunci yang sama, lalu ssh ditolak. Alasan maintainer: T-26 menunjukkan ping bukan
   tanda yang bisa dipegang. Akibatnya worker yang menolak kunci karena sebab lain juga terbaca `locked` (§15.6).
8. `[USUL]` Tanda perlambatan tanpa pembaca suhu (U76): keluaran `pmset -g therm` selain baris yang menyatakan
   tidak ada yang tercatat = `warning`. Bentuk aslinya belum pernah terlihat (T-31), jadi aturan ini bisa memberi
   peringatan palsu pada keluaran yang belum dikenal; arahnya dipilih supaya tidak ada perlambatan yang terlewat.
9. `[USUL]` Baris `SleepDisabled` yang tidak ada di `pmset -g` dibaca 0, sampai T-35 butir (a) memastikan
   bentuknya. Kalau ternyata keliru, `awake` bisa melapor `failed` padahal nilainya sudah benar.
10. `[USUL]` Field `keepAwake` = ada proses `caffeinate` berbendera `-s` di worker, milik siapa pun; BSD §9.4
    menulis milik app Sidekick. Temuan penyusun saat revisi K26: job Sidekick sendiri jalan di bawah
    `caffeinate -i <perintah>`, dan perintah yang argumennya memuat bendera berhuruf `s` (contoh `curl -sS`) ikut
    cocok, jadi kartu bisa menulis terjaga padahal `worker.keepAwake` mati. Diperbaiki maintainer 03-12
    (`a2bd0dc`): yang dibaca hanya opsi `caffeinate` sendiri, berhenti di kata pertama yang bukan opsi; `-t` dan
    `-w` memakan satu nilai sesudahnya. Pola barunya dicoba penyusun pada delapan baris karangan (bukan di worker):
    `caffeinate -i curl -sS` dan `caffeinate -t 5 make -s` tidak cocok; `caffeinate -w 12 -is` cocok. Yang tetap
    dari usul ini: milik siapa pun.
11. Pemasang. Aturan tidur worker dibangun seperti §15.4 butir 12. Kedua pemasang memeriksa berkas aturannya dengan
    `visudo -cf` sebelum memindahkannya ke tempatnya. Aturan suhu ditulis dengan nama akun, bukan id
    angka: app menolak nama di luar pola huruf, angka, `_`, `.`, `-`, dan barisnya menolak argumen. Temuan penyusun
    dari membaca pola itu (tidak diuji): nama yang sama dengan kata kunci sudoers lolos (alasan butir 12 memakai id
    angka); akibat terburuknya di sini akun lain di Mac itu ikut boleh menjalankan pembaca suhu. U65 dibangun
    maintainer 03-12 (`a2bd0dc`; dicocokkan penyusun dengan kode). Kedua pemasang, sebagai root dan sebelum menulis
    apa pun, memeriksa tiap jalur yang mereka tulisi: pemasang suhu `/usr/local`, `/usr/local/sbin`, berkas suhu,
    dan `/etc/sudoers.d`; pemasang aturan tidur folder rumah root (tempat berkas sementaranya) dan
    `/etc/sudoers.d`. Jalur yang ada
    tetapi bukan milik root, atau bisa ditulis grup atau akun lain → exit 5 dan tidak ada yang dipasang; menurut
    kode, pesannya tampil di bawah tombol. Symlink diikuti, jadi tautan milik root ke folder pengguna tidak lolos. Jalur yang
    belum ada dilewati, lalu dibuat root. Selftest app menjalankan cek itu pada jalur nyata. Di host pemilik
    tiga jalur yang ada (`/usr/local`, `/etc/sudoers.d`, folder rumah root) lolos (dibaca penyusun 03-12: milik
    root, tidak bisa ditulis grup atau akun lain); `/usr/local/sbin` dan berkas suhu belum ada. Worker tidak dicek.
    Yang belum diuji: cek itu sebagai root sungguhan lewat jendela sandi (T-35 butir (c)).
    Akibat bagi pengguna, patut masuk catatan rilis: di Mac yang `/usr/local` atau `/usr/local/sbin`-nya milik
    pengguna (bacaan penyusun: bisa terjadi di Mac yang pengelola paketnya pernah memasang ke `/usr/local`; tidak
    dicek di sesi ini) tombol
    Aktifkan pembacaan suhu kini menolak, dan Sidekick tetap memakai tanda perlambatan macOS. Pesan tolakannya
    hanya berbahasa Inggris (dibaca penyusun: teksnya tidak ada di tabel terjemahan app).
12. `sidekick awake rule` jalan di peran apa pun, karena hanya mencetak; `awake` dan `awake off` tetap hanya
    worker. `board.json` menambah `waitMinutes` dan `workers[].reason` (BSD §9.3).
13. Teks yang disusun maintainer dari pola D-31, bukan disalin dari brief (menurut laporan build): pesan Telegram
    untuk job kedaluwarsa, disk, suhu, tidur dimatikan, dan worker terkunci. Desainer mencontohkan sebagian di
    antaranya (DBD D-31); kecocokannya belum dicek: review desainer 03-12 tidak menilai pesan Telegram, karena
    tidak ada tangkapannya (DBD §14). Semua kata tidur worker memakai nama kerja K25 sampai DBD D-36 dijawab.
14. Tes. Config dasar dipatok `workers[].maxJobs` 1, `queue.waitMinutes` 0, dan `quota.auto` false, supaya cek
    v1.2 tidak berubah. Dua cek waktu lama (batas waktu papan dan batas waktu alat MCP) gagal saat beban mesin
    tinggi dan lulus saat diulang, juga tanpa perubahan batch itu: menurut laporan bukan regresi. Menurut laporan
    yang sama tidak ada tes yang memanggil provider, `sudo`, atau `pmset` asli.
15. Belum ada: nomor versi (masih 1.2.0, sedangkan README sudah menulis versi 1.3); AC19 tidak
    diukur ulang; semua uji di worker (§15.3). Sudah ada sesudah `3e327f2`: README, README bahasa Indonesia,
    `cli/README.md`, dan INSTALL-AGENT (bagian dokumentasi T53; menurut laporan build janji jatuh ke host saat sibuk
    sudah diganti antre). Review desainer atas tangkapan build jalan 03-12 (DBD §14).
16. Bawaan tidur worker mati (PRD K27; diganti di 1.3.1, §15.8 butir 2), dibangun maintainer 03-12 (`72e3c5a`; dicocokkan penyusun dengan
    selisihnya, tidak dijalankan). Di CLI: config tanpa kunci `worker.disableSleep` dibaca `false`, jadi `awake`
    menulis `reason` `disabled` dan tidak memanggil sudo; satu cek baru menguji itu dengan aturan tiruan terpasang
    dan saklar menyala. Di app: pilihan bawaan setelan itu mati; yang ditulis ke config hanya `true`; memindah
    setelan dari menyala ke mati memanggil `awake off` lebih dulu. Dokumentasi pengguna menulis mati secara
    bawaan, belum diuji di semua Mac, dinyalakan sendiri, dan tetap butuh aturan sudo. Menurut laporan build
    peringatan `sleepDisabled` tidak diubah. Saat revisi K27 ditulis commit itu belum ada di `main`: kode di `main` masih berbawaan menyala,
    jadi rilis harus memuat `72e3c5a`.
    Akibat cara menulis itu: batasan di §15.6 (sengaja mati tidak terbedakan dari belum disetel).
    Di host pemilik saat itu (dibaca penyusun, tidak diubah): CLI yang terpasang dan proses `watch` menunjuk ke
    berkas CLI di pohon kerja repo ini, jadi sejak penggabungan `8c2cbad` kode v1.3 sudah dibaca di host walau
    nomor versinya 1.2.0; proses `watch` yang jalan dimulai sebelum penggabungan itu; app host masih bundel 1.2.0.

### 15.8 Susulan rilis 1.3.1 dan 1.3.2, dan hasil uji 03-12 serta 04-12
Dasar: kode pada `d12986d` (dibaca penyusun 04-12), catatan rilis, laporan build, dan catatan uji di luar repo.
Rujukan `path:baris` di §15.8 dan §16 menunjuk `d12986d`, bukan `8967875`. Tes tidak dijalankan penyusun: keluaran
tes rilis 1.3.2 di luar repo memuat 399 baris lulus tanpa baris gagal (1.3.1: 396), dan `cli/tests/cli.sh` pada
`d12986d` berisi 381 baris berawalan `t "`.

Yang berubah di kode:
1. About (1.3.1, PRD R92): panel About bawaan macOS (`app/Sources/App.swift:563`), dibuka dari butir di menu bar
   terbuka (`:190`) dan dari menu app (`:64`). Versi dan nomor build dibaca dari Info.plist, yang juga mendapat
   baris hak cipta. Kredit disusun di kode mengikuti README dan memuat lima tautan keluar, dibuka hanya atas klik.
   Belum dinilai desainer (DBD D-37).
2. Bawaan tidur worker menyala (1.3.1; mengganti bagian bawaan U77 dan §15.7 butir 16): config tanpa kunci
   `worker.disableSleep` dibaca `true` (`cli/sidekick:1701`); hanya `false` tertulis yang mematikannya. App memakai
   bawaan yang sama (`app/Sources/Model.swift:396`) dan menulis pilihan pengguna apa adanya, `true` maupun `false`
   (`:385`). Akibatnya batasan §15.6 tentang sengaja mati yang tidak terbedakan dari belum disetel gugur. Worker
   yang aturan R91-nya sudah terpasang dan config-nya tanpa kunci itu mulai menahan tidur begitu diperbarui ke
   1.3.1. Tanpa aturan: `no-rule`, nol sudo.
3. Folder kerja per slot (1.3.1; mengubah §3): `~/.sidekick/work/<nama>-<hash8>` untuk slot pertama dan akhiran
   `-<k>` untuk slot ke-k (`cli/sidekick:414`–`416`). Slot terkunci selama job jalan, jadi dua job tidak pernah
   berbagi folder, dan `node_modules` di folder slot itu tetap dipakai job berikutnya. Perbaikan pertama (folder
   per job, `b741d97`) membuang pemakaian ulang itu dan diganti pada hari yang sama (`769579a`). Akibatnya satu
   folder sumber bisa punya sampai `maxJobs` salinan `node_modules` di worker.
4. `app push` menunggu PID (1.3.2; mengganti bacaan penyusun di U57 tentang jeda 2 dtk): PID app lama dicatat,
   perintah tutup dikirim, ditunggu sampai PID itu hilang (paling lama 15 dtk), baru app dibuka, lalu ditunggu PID
   yang bukan PID lama (paling lama 10 dtk). Tidak muncul → penanda dihapus dan `awake off`
   (`cli/sidekick:1660`–`1681`).
5. `health` tidak memasukkan `sleepDisabled` ke `warn[]` selama `sleepAuto` true (1.3.2, `cli/sidekick:1604`;
   mengganti kalimat selalu masuk `warn[]` di U79). `watch` dan app sudah membedakannya sejak 1.3.0; yang berubah
   keluaran `health` dan hitungan butir di kartu. Selisihnya dengan kata PRD K25: PRD §37.
6. `usage` tanpa `--json` mencetak tabel per provider dan model dengan satu baris jumlah (1.3.2,
   `cli/sidekick:1320`–`1333`); butuh `jq`, seperti `--json`.

Butir uji §15.3 yang berubah keadaannya:
- SELESAI T-32 (03-12, pemilik di depan worker). Yang dijalankan dua `run` berbeban CPU 120 dtk dari folder yang
  sama, bukan satu job CI dan satu `run` seperti rancangan butir itu. Worker memegang 2 dari 2 slot ±110 dtk; beban
  1 menit naik dari 2,6 ke puncak 6,1; memori bebas 55–59%; tanpa peringatan suhu; lama job 121 dan 122 dtk, sama
  dengan job tunggal. Temuan: kedua job berbagi folder kerja, job yang selesai lebih dulu menghapusnya, dan job
  kedua berakhir `pull-failed` (butir 3). Diulang dengan 1.3.1: keduanya `ok`, hasil keduanya kembali ke host,
  folder kerja bersih, puncak beban 3,7. `maxJobs` 2 menjadi keadaan akhir di host pemilik.
- SELESAI SEBAGIAN T-35 (03-12, pemilik di depan worker; satu MacBook Air, macOS 27.2.1 menurut bacaan 02-12). (a) Dengan nilai 0 baris
  `SleepDisabled` tetap ada dan bernilai 0 (dibaca penyusun dari log uji: 10 sampel), jadi andaian §15.7 butir 9
  tidak terpakai di mesin itu. (b) Aturan dipasang lewat tombol di app: berkas milik root bermode 440 berisi persis
  baris R91; dua argv itu jalan tanpa sandi (saklar mati → 0 dalam ±10 dtk, menyala → 1 dalam ±20 dtk);
  `sudo -n pmset -g` dan `sudo -n true` ditolak. (e) Keluar biasa dari app (⌘Q) → 0 dengan `reason` `quit`; dibuka lagi → 1.
  Belum: (c) batal di jendela sandi dan baris yang diubah; (d) lid ditutup 10 menit dengan nilai 1 lalu 0; (e)
  logout, mematikan Mac, dan paksa keluar; `pmset` berargumen lain dan `-b` di (b); pengaman baterai di bawah 20%;
  job yang sedang jalan saat tidur dilepas. Bawaan dinyalakan di 1.3.1 dengan sisa ini belum dijalankan: syarat di
  §15.3 (T-35 seluruhnya sebelum bawaan menyala) diganti keputusan pemilik 03-12 (PRD §37).
- BERJALAN T-34: pengukuran mulai 03-12 23:43; bacaan dua minggunya jatuh 17-12.
- T-29, salin ke tempat terpasang dan buka ulang: teruji. Push 1.3.0 ke 1.3.1 (03-12): salinan, `Sidekick.app.old`,
  dan tanda tangan lulus, tetapi app worker tidak terbuka lagi dan `disablesleep` kembali 0 dengan `reason`
  `quit`. Itu yang dibaca penyusun dari kode pada revisi K27 (U57). Push 1.3.1 ke 1.3.2 dengan kode 1.3.2 (04-12):
  5 dtk, PID lama hilang, PID baru muncul, `disablesleep` tetap 1 sepanjang jeda (`reason` `push` lalu `on`).
  Catatan uji: sesudah push itu `Sidekick.app.old` di worker ternyata sudah 1.3.2 dan asalnya belum diketahui;
  mundur ke 1.3.1 di worker itu = pasang dari rilis, bukan dari `.old`.
- Uji semua fitur 1.3.1 di mesin pemilik (03-12): lulus untuk perintah baca, `run` ke worker dan tarik hasil,
  antre, `claim` penuh, web, MCP, uji Telegram, dan saklar; menemukan butir 4 sampai 6. Tidak diuji karena mengubah
  mesin: `clean run`, `tools sync`, `files sync`, `watch install`. Tetap belum: tombol izin Keychain di app (T-27),
  T-25 ulang, T-28.

## 16. v1.3.3: pembaruan app (R93–R105)
Tanda seperti PRD §16. Pokoknya disetujui pemilik (PRD K28); cara kerja di bawah rancangan penyusun dan belum ada
kodenya. PRD Q46–Q55 dijawab pemilik lewat PRD K29 (04-12): yang dibangun adalah usul di PRD §38.8, bukan bawaan
amannya. Butir di bawah yang berubah karena itu bertanda K29. Yang masih terbuka: DBD D-37 (desainer); kode boleh
jalan lebih dulu (PRD K29). Dibangun dan dirilis di 1.3.3 pada 04-12; yang sudah teruji dan yang belum: §18.1.

### 16.1 Arsitektur
```
App (butir menu, tawaran) ──┐
watch (sekali sehari) ──────┼─▶ sidekick update --check ── GET releases/latest ──▶ GitHub
Terminal ───────────────────┘        └ state/update.json
sidekick update ── unduh zip + SHA256SUMS ── cocokkan sha256 ── periksa bundel ── tukar ── buka ulang app
      └ sidekick update sync ── worker menyala, kosong, lebih tua ──▶ app push (yang ada)
watch ── sesudah tiap pembacaan kesehatan ──▶ update sync ──▶ worker yang tadi tertunda
```
- CLI tetap pusat (§1): satu perintah baru, `update`; app hanya memanggilnya (pola `app/Sources/Workers.swift:72`).
- Tidak ada daemon dan tidak ada kerangka pembaru pihak ketiga (§2).

### 16.2 Temuan penyusun (04-12; baca kode, GET baca-saja ke API dan halaman rilis GitHub, dan unduhan rilis 1.3.2 ke folder sementara yang lalu dihapus, dua kali; tidak ada yang dipasang)
1. API: `GET` ke `releases/latest` repo itu di `api.github.com` tanpa token → 200. Field yang terlihat: `tag_name`
   (`v1.3.2`), `draft` dan `prerelease` (keduanya false), `published_at`, `html_url`, `body` (866 karakter), dan
   `assets[]` berisi `name`, `size`, `digest` (`sha256:` dan 64 hex), `browser_download_url`. Header jatah: 60
   permintaan per jam. Saat dibaca 04-12 sekitar pukul 10:35 sudah 23 terpakai dalam jam itu, lebih banyak daripada
   yang dikirim penyusun (paling banyak tiga), jadi jatah itu dipakai juga oleh alat lain di alamat IP yang sama.
2. `digest` zip di jawaban API sama dengan baris zip di `SHA256SUMS`.
3. Unduhan aset dari `github.com` dijawab 302 ke `release-assets.githubusercontent.com` dengan alamat bertanda
   tangan sementara. `curl` yang dibatasi ke `https` untuk permintaan dan pengalihan: 200 sesudah satu pengalihan.
   `objects.githubusercontent.com` (disebut PRD K28) tidak terlihat dipakai.
4. `SHA256SUMS` berisi dua baris berbentuk `<64 hex>  <nama berkas>`, untuk zip dan dmg; `shasum -a 256 -c` atas
   baris zip lulus.
5. Zip 1.3.2: 4,9 MB, satu akar `Sidekick.app`, 18 entri, tanpa jalur mutlak, `..`, atau symlink. Dibuka dengan
   `ditto -x -k`: `codesign --verify --deep --strict` lulus, tanda tangan ad-hoc tanpa tim, pengenal bundel
   `io.github.sidekick`, versi di Info.plist dan di CLI di dalam bundel sama dengan tag. `spctl` menolaknya,
   seperti bundel terpasang (T-29).
6. Karantina: berkas hasil `curl` dan bundel hasil `ditto` hanya membawa `com.apple.provenance`, tanpa
   `com.apple.quarantine` (macOS 27.2.1, dari sesi terminal); bundel terpasang di host juga begitu. Belum dicoba
   dari proses anak app.
7. `plutil -extract <kunci> raw` membaca `tag_name`, `prerelease`, dan `assets.<n>.digest` langsung dari jawaban
   API (dicoba di macOS 27.2.1). Jadi pengecekan tidak butuh `jq` dan tidak menambah syarat macOS 15 (§15.6).
   Belum dicoba di macOS 14.
8. Host pemilik (dibaca, tidak diubah): folder `/Applications` bisa ditulis akun itu, `Sidekick.app` di dalamnya
   miliknya dan berversi 1.3.2, dan tidak ada `Sidekick.app.old`. CLI di PATH dan LaunchAgent `watch` menunjuk
   berkas CLI di pohon kerja repo ini.
9. `watch install` menulis jalur CLI yang sedang dipakai ke LaunchAgent (`cli/sidekick:2105`), dan sebagian besar
   dari 22 baris CLI yang memuat jalur itu memanggil CLI itu sendiri. bash membaca skrip dari berkas yang sudah ia
   buka, dan pemindahan bundel tidak mengubah berkas itu. Jadi `watch` lama terus jalan dengan kode lama sambil
   memanggil CLI baru di jalur yang sama, sampai ia dimulai ulang. Dicoba penyusun dengan dua skrip karangan di
   folder sementara: skrip yang sedang jalan selesai dengan kode lamanya sesudah foldernya dipindah, dan panggilan
   ke jalurnya sendiri mengenai skrip baru.
10. App memanggil CLI di dalam bundelnya lebih dulu (`app/Sources/Model.swift:272`) dan membaca keluarannya lewat
    pipa (`:282`). Proses anak yang menutup app induknya kehilangan pembaca pipa itu.
11. Kartu worker menandai versi app worker yang berbeda dari host, bukan yang lebih tua
    (`app/Sources/Workers.swift:366`), dan `app push` menyalin bundel terpasang di host apa pun versinya
    (`cli/sidekick:1662`).
12. Server web menyimpan sesi di memori (`cli/web/server.rb:21`): `watch` yang dimulai ulang mengeluarkan semua
    sesi HP.
13. `mv` tidak menukar dua folder dalam satu langkah. macOS punya panggilan sistem `renamex_np` dengan `RENAME_SWAP`,
    yang menukar dua jalur secara atomik di volume yang mendukungnya. Dicoba penyusun di folder sementara, pada
    volume APFS yang sama dengan `/Applications` di mesin ini (macOS 27.2.1), lewat `/usr/bin/ruby` bawaan (2.6,
    pustaka Fiddle): dua folder bertukar isi dalam satu panggilan. `/usr/bin/ruby` sudah dipakai `watch` untuk
    halaman web berlogin (`cli/sidekick:2135`). Belum dicoba pada `/Applications`, pada bundel yang sedang jalan,
    dan di macOS 14 dan 15.
14. Info.plist memuat `LSMinimumSystemVersion` (14.0), jadi bundel baru bisa diperiksa terhadap macOS mesin itu
    sebelum dipasang.
15. Alamat landing page (PRD K28) menjawab 404 pada percobaan pertama 04-12 dan 200 pada pukul 10:38 hari yang sama;
    halaman itu memuat tautan ke halaman rilis repo. Isinya tidak dinilai penyusun.
16. `GET` ke `releases/tags/v1.3.2` menjawab bentuk yang sama dengan `releases/latest` (20 kunci tingkat atas di
    keduanya, daftar aset sama). Jadi alamat pengganti untuk tes bisa menunjuk satu rilis tertentu (PRD Q48).
    Pada prarilis: repo ini belum punya, jadi dicoba 04-12 siang di satu repo publik lain yang punya prarilis. Di
    sana `releases/latest` menjawab rilis biasa terbaru walau prarilisnya lebih atas di daftar rilis;
    `releases/tags/<tag>` atas prarilis itu menjawab field yang dibaca U81 dengan `prerelease` true dan `digest`
    per aset; unduhan asetnya dijawab 302 ke host aset yang sama (temuan 3). Belum dicoba di repo ini, dan belum
    dicoba menjadikan prarilis rilis terbaru.

### 16.3 Rancangan (usulan penyusun)
- U81 Pengecekan (R93, R95). Alamat API dipatok di kode; `curl -sS -m 10`, tanpa token dan tanpa kuki. Jawabannya
  tak tepercaya: `tag_name` harus berbentuk `v<angka>.<angka>.<angka>`, selain itu `error` `shape`; `draft` atau
  `prerelease` true diabaikan. K29 (PRD Q48): selama alamat pengganti `SIDEKICK_UPDATE_API` terpasang, `prerelease`
  true tidak diabaikan (`draft` tetap diabaikan). Alamat pengganti itu satu URL penuh untuk permintaan rilis, dan
  host-nya tunduk pada daftar izin U82 (bacaan penyusun atas PRD AC66). Versi dibandingkan angka per angka di bash, bukan sebagai teks. `body` dipotong
  2000 karakter dan diperlakukan sebagai teks biasa. Hasil ke `state/update.json` (BSD §10.3).
  Pemanggil otomatis (`watch` di host; app di worker dan di host tanpa `watch`) memakai `--auto`: tunduk pada
  `update.auto`, dan tidak mengirim permintaan kalau pengecekan terakhir lebih muda dari 24 jam; sesudah gagal,
  paling cepat 1 jam kemudian. Tanpa `--auto` (butir menu, Terminal) selalu bertanya. Dengan begitu, berapa pun
  pemanggilnya, paling banyak satu permintaan otomatis per mesin per hari. Pengecekan tidak pernah mengunduh aset.
- U82 Unduh (R96, R103). Alamat zip dan `SHA256SUMS` disusun dari versi yang sudah lulus validasi, bukan diambil
  dari jawaban API. Pengalihan diikuti dengan tangan: permintaan pertama tanpa mengikuti; alamat tujuannya harus
  `https` dan host-nya ada di daftar izin; lalu diunduh tanpa pengalihan kedua. Daftar izin (K29, PRD Q46):
  `api.github.com`, `github.com`, `release-assets.githubusercontent.com`, `objects.githubusercontent.com`. Batas ukuran 100 MB.
  Tujuan: `state/update/<versi>/`, mode 700. Tanpa token, jadi tidak ada rahasia yang bisa terbawa ke host lain.
- U83 Cocokkan (R96). Baris `SHA256SUMS` yang nama berkasnya persis nama zip dan berisi 64 hex dibandingkan dengan
  `shasum -a 256` zip itu. `[USUL]` tambahan: kalau jawaban API terakhir membawa `digest` untuk zip itu, nilainya
  juga harus sama; itu saluran kedua, bukan pihak kedua (§16.5 butir 1). Tidak cocok → folder unduhan dihapus,
  keluar 1.
- U84 `[USUL]` Periksa bundel sebelum dipasang, tanpa menjalankan apa pun darinya. Daftar isi zip punya satu akar
  `Sidekick.app`, tanpa jalur mutlak, `..`, atau symlink; dibuka dengan `ditto -x -k`; `codesign --verify --deep
  --strict` lulus; pengenal bundel `io.github.sidekick`; versi di Info.plist dan baris `VERSION=` CLI di dalamnya
  (dibaca sebagai teks) sama dengan versi yang diminta; `LSMinimumSystemVersion` tidak di atas macOS mesin itu.
- U85 Tukar dan buka ulang (R97, R98; pola `app push`). Syarat: folder `/Applications` bisa ditulis akun itu dan
  bundel lama miliknya. Salah satunya tidak terpenuhi → keluar 4 sebelum mengunduh apa pun. K28 menyebut milik
  pengguna saja; yang menentukan pemindahan adalah izin tulis folder induknya, jadi keduanya dicek.
  Bundel baru disalin ke `Sidekick.app.new`; karantina dihapus dari salinan itu, hanya di titik ini, sesudah U83.
  `[USUL]` Tukar satu langkah: `Sidekick.app.new` dan `Sidekick.app` ditukar dengan `renamex_np` (`RENAME_SWAP`)
  lewat `/usr/bin/ruby` (temuan 13), jadi tidak ada saat tanpa `Sidekick.app`. Sesudah itu `Sidekick.app.old` yang
  lama dihapus dan `.new`, yang kini berisi bundel lama, dipindah menjadi `Sidekick.app.old`.
  K29 (PRD Q55): kalau jalan itu tidak tersedia (panggilan gagal atau `ruby` tidak ada), pembaru tidak menolak dan
  memakai cadangan, yaitu urutan `app push` yang ada (`.old` lama dihapus;
  `Sidekick.app` dipindah ke `.old`; `.new` dipindah ke `Sidekick.app`), dengan sekejap tanpa `Sidekick.app`, dan
  `.old` dikembalikan kalau pemindahan kedua gagal. Di jalan cadangan itu kata atomik di K28 tidak terpenuhi persis.
  Jalan yang dipakai ditulis di keluaran dan di log.
  `app push` di worker tidak diubah dan tetap memakai dua pemindahan.
  Dipakai pemindahan, bukan penimpaan, supaya proses yang masih membaca bundel
  lama, termasuk CLI yang sedang menjalankan pembaruan itu, tidak terganggu (temuan 9).
  Buka ulang: PID app dicatat → tahap ini dilepas dari app, dengan keluaran ke berkas log (temuan 10) → app ditutup
  → PID lama hilang (paling lama 15 dtk) → `open` → PID baru (paling lama 10 dtk). App yang tidak sedang jalan
  tidak dibuka. Di worker penanda `~/.sidekick/push` dipakai seperti `app push`, supaya penutupan tidak melepas
  `disablesleep`.
  `watch` yang LaunchAgent-nya menunjuk CLI di dalam bundel itu dimulai ulang sesudah tukar (temuan 9); yang
  menunjuk tempat lain tidak disentuh.
- U86 `[USUL]` Mundur otomatis. PID baru tidak muncul dalam 10 dtk → bundel ditukar balik, app lama dibuka,
  keluar 1. Tanpa itu host tertinggal tanpa app sampai ada yang melihatnya. Mundur dengan tangan: IPD.
- U87 Selaraskan worker (R99). `sidekick update sync` = satu putaran. Per worker: versi app worker dari pembacaan
  kesehatan terakhir dibandingkan dengan versi bundel terpasang di host (Info.plist, bukan `VERSION` CLI: yang
  disalin `app push` adalah bundel itu). Lebih tua dan menyala → `app push`, yang memegang semua slot atau berhenti
  kalau worker sibuk. Sibuk, terkunci, atau mati → dicatat tertunda dengan sebabnya (BSD §10.4). Sama atau lebih
  baru → tidak disentuh: worker tidak pernah diturunkan. Dipanggil `sidekick update` sesudah host terpasang, dan
  `watch` sesudah tiap pembacaan kesehatan (5 menit). Tanpa `watch` hanya putaran pertama yang jalan; worker yang
  tertunda menunggu tombol Perbarui app atau putaran dengan tangan.
  K29 (PRD Q50): putaran berlaku tiap kali app worker lebih tua dari bundel terpasang di host, dari mana pun bundel
  itu datang (pembaru, pasang dengan tangan, atau build lokal). `update.syncWorkers` `false` → tidak ada putaran
  dari `watch` maupun dari `sidekick update`; `update sync` yang diketik sendiri tetap jalan.
  K29 (PRD Q54): app worker yang memeriksa sendiri (R100) hanya memberi tahu, dengan kalimat bahwa host yang
  menyalin versinya. `sidekick update` di Terminal worker memasang (U85), dan worker itu lalu lebih baru dari host.
- U88 Repo git (R102). CLI yang jalurnya, sesudah symlink diikuti, berada di bawah folder yang memuat `.git`
  menolak `update` (bagian pasang) dan menyarankan `git pull`. Dicari dengan menelusuri folder induk, tanpa
  memanggil `git`: di Mac tanpa alat pengembang, memanggil `git` memunculkan dialog pemasangan. `update --check`
  dan `update sync` tetap jalan di sana.
  K29 (PRD Q47): app memanggil CLI di dalam bundelnya (temuan 10), dan CLI itu tidak berada di bawah `.git`, jadi
  tombol Pasang di app tidak ditolak butir ini; itu yang disetujui. Supaya app bisa menulis kalimat peringatannya,
  `update --check --json` membawa `devCli` (BSD §10.3): true kalau salah satu jalur pasang CLI yang dikenal app
  (`app/Sources/Model.swift:272`) atau jalur CLI di LaunchAgent `watch` menunjuk berkas di bawah folder ber-`.git`.
  Field itu rancangan penyusun. Sesudah pasang dari app, putaran sync pertama dijalankan CLI bundel dengan bundel
  baru; putaran berikutnya dijalankan `watch` dari CLI repo, dengan kode yang ada di pohon kerja itu.
- U89 Pesan Telegram (R104). Di host, sesudah putaran sync: versi bundel host sama dengan versi tiap worker menurut
  aturan PRD Q49 → satu pesan kelas `info` lewat kotak keluar yang ada. `state/update/told` menyimpan versi yang
  sudah diberitahukan, jadi satu pesan per versi. Tidak ada pesan untuk pembaruan yang gagal: yang terlihat tanda
  di kartu worker dan teks di app.
  K29 (PRD Q49): yang dihitung = worker yang sedang menyala, yaitu yang menjawab ssh pada putaran itu. Worker yang
  mati, terkunci, atau dimatikan saklarnya tidak menahan pesan dan disebut tertinggal di dalamnya; saat kembali ia
  diselaraskan tanpa pesan kedua. Worker menyala yang masih tertunda karena sibuk menahan pesan sampai selaras.
  Worker yang lebih baru dari host tidak diatur K29; rancangan penyusun: tidak menahan pesan dan disebut dengan
  versinya.
  Saklar yang dimatikan dihitung tidak menyala = bacaan penyusun: `app push` menolak worker itu
  (`cli/sidekick:1665`).
- U90 Menunggu job (K29, PRD Q52). Sesudah unduhan lulus U83 dan U84 dan sebelum tukar, `update` menunggu selama
  di mesin itu ada job `run` yang berjalan atau antre: berkas di `state/running/` ber-`kind` `run` dengan PID
  hidup, atau tiket ber-`kind` `run` di `state/queue/`. Bacaan penyusun atas kata di host itu: termasuk job yang dikerjakan worker,
  karena proses `run`-nya hidup di host dan memanggil CLI lewat jalur bundel (temuan 9). Job `claim` tidak
  ditunggu: K29 menyebut job `run`. Dicek tiap 5
  dtk, tanpa batas waktu; satu baris menyebut sebab dan jumlah job. Batal (Ctrl-C, atau Batal di app) → folder
  unduhan dihapus dan bundel tidak berubah. `sidekick update --force` melewati tunggu ini. Selang 5 dtk dan tanpa
  batas waktu = rancangan penyusun.
  Di worker (pasang dari Terminal, PRD Q54) tunggu ini tidak berlaku: Q52 menyebut host (bacaan penyusun). Job yang
  sedang dikerjakan worker itu tidak ditahan, berbeda dari `app push` yang memegang semua slot; pengaruh tukar pada
  job seperti itu belum diuji (T-38).

### 16.4 Butir uji
- SEBAGIAN T-36 (04-12, penyusun, baca-saja ke GitHub dari host): temuan 1 sampai 7 dan 16. Belum: jawaban dan header saat
  jatah habis; `plutil` atas jawaban itu di macOS 14 dan 15; ada tidaknya karantina kalau pengunduhnya proses anak
  app; host pengalihan selain yang terlihat.
- SEBAGIAN T-37 (dijalankan 04-12 lewat CLI; hasil dan sisanya di §18.1). Rancangan semula (maintainer dan pemilik; mengganti app di host = izin pemilik): pembaruan host dari 1.3.2, dengan
  cara menurut PRD Q48 (dijawab lewat K29: lewat prarilis; caranya di akhir bagian ini). Dicatat: lama, PID lama dan baru, versi sesudahnya, isi `Sidekick.app.old`, jalan tukar
  yang dipakai (satu langkah atau cadangan, temuan 13) dan apakah `Sidekick.app` pernah tidak ada, `watch`
  (dimulai ulang atau tidak, dan kode mana yang ia jalankan), sesi web, apakah macOS meminta izin saat app ditutup
  dari proses anaknya dan dari Terminal, dan apakah tahap yang dilepas bertahan sesudah app tertutup.
- SEBAGIAN T-38 (butir (c) dijalankan 04-12; §18.1). Rancangan semula (maintainer dan pemilik, di worker): sinkron worker. (a) worker kosong → `app push` dalam satu
  putaran, `disablesleep` tetap dipegang; (b) worker memegang job → tertunda tampil di kartu → sesudah job selesai
  putaran berikut mengirimnya; (c) worker mati lalu menyala; (d) worker lebih baru dari host → tidak disentuh;
  (e) sesudah K29: bundel host diganti dengan tangan → worker ikut (Q50), dan `sidekick update` dari Terminal worker
  selagi worker itu memegang job (Q54, U90).
- TERBUKA T-39 (maintainer): jalur gagal di mesin sungguhan dengan folder tujuan pengganti, bukan `/Applications`:
  sha256 tidak cocok, unduhan terputus, folder tidak bisa ditulis, dan bundel yang tidak mau jalan (U86). Sesudah
  K29: pemasangan selagi satu job `run` berjalan (U90), dan tukar satu langkah yang dibuat tidak tersedia (U85).
- TERBUKA T-40 (maintainer): satu pesan Telegram saat semua mesin selaras, dan worker yang tertinggal (PRD Q49;
  K29: worker yang tidak menyala disebut tertinggal dan tidak menahan pesan).
Tidak bisa diuji di mesin pemilik: macOS 14 dan 15, dan akun yang bukan admin.

Cara T-37 sesudah K29 (PRD Q48). Urutan langkah, izin, dan syarat lulusnya: IPD, Pengujian v1.3.3.
- Build uji = kode 1.3.3 bernomor versi 1.3.2 dengan nomor build di atas 7 (rilis 1.3.2 ber-build 7), dibuat
  `app/build.sh`, tidak diterbitkan. Nomor versinya sama dengan worker, jadi penyelarasan tidak menyentuh worker
  karena build itu. Nomor itu rancangan penyusun.
- Rilis 1.3.3 terbit sebagai prarilis, dan `SIDEKICK_UPDATE_API` menunjuk `releases/tags/v1.3.3` (temuan 16).
- Dari Terminal, CLI di dalam bundel dipanggil dengan jalur penuhnya: CLI di PATH host pemilik menolak (U88).
- Dari app, alamat pengganti dipasang di lingkungan app saat dibuka (`open --env` ada di macOS 27.2.1; belum
  dicoba); app meneruskan lingkungannya ke CLI (`app/Sources/Model.swift:284`).

### 16.5 Keamanan
1. Yang dipercaya: TLS ke GitHub dan akun pemilik repo. `SHA256SUMS` datang dari rilis yang sama dengan zip-nya,
   jadi mencocokkannya menangkap unduhan rusak, bukan rilis yang diganti (PRD Q51). Siapa pun yang bisa
   menerbitkan rilis di repo itu bisa memasang kode di tiap mesin yang menekan pasang, dengan hak akun pengguna
   itu; di worker yang aturannya terpasang, hak itu memuat dua perintah `sudo` yang dipatok (§15.4 butir 7, 12).
   K29 (PRD Q51): risiko ini diterima pemilik untuk 1.3.3; tanda tangan rilis dirancang untuk rilis sesudahnya.
2. Tanpa notarisasi (PRD §8 Q1): macOS tidak memeriksa asal bundel yang dipasang pembaru, dan unduhan `curl` tidak
   dikarantina (temuan 6), jadi Gatekeeper tidak ikut menilai. Pembaru adalah satu-satunya pemeriksa. Tanda tangan
   ad-hoc yang lulus `codesign` membuktikan bundel utuh, bukan asalnya.
3. Tidak ada yang dijalankan dari unduhan sebelum tukar selesai: tidak ada skrip pasang, dan versi CLI dibaca
   sebagai teks. Sesudah tukar yang jalan adalah app baru itu sendiri.
4. Masukan tak tepercaya: jawaban API (versi divalidasi sebelum dipakai di alamat dan nama berkas; catatan rilis
   ditulis sebagai teks, §10 butir 1) dan daftar isi zip (jalur diperiksa sebelum dibuka).
5. Permintaan tidak membawa token, data pengguna, isi config, atau id mesin. Yang terlihat GitHub: alamat IP,
   waktu, dan nama serta versi Sidekick di `User-Agent`.
6. Tanpa `sudo` dan tanpa jendela sandi. Tidak bisa ditulis → berhenti dengan teks unduh manual.
7. Memasang di mesin itu selalu atas klik atau perintah. Yang otomatis hanya pengecekan, yang bisa dimatikan, dan
   `app push` ke worker dari bundel yang sudah terpasang di host (PRD K28). K29 (PRD Q50): itu berlaku untuk bundel
   apa pun di `/Applications` host yang bernomor lebih tinggi dari worker, termasuk build lokal yang dipasang
   dengan tangan; bundel seperti itu tidak melewati pemeriksaan U83 dan U84.
8. Folder unduhan bermode 700 di bawah folder data Sidekick dan dihapus sesudah berhasil maupun gagal.
   `Sidekick.app.new` yang tertinggal dari percobaan gagal dihapus pada percobaan berikutnya.
9. Alamat pengganti `SIDEKICK_UPDATE_API` hanya untuk tes dan hanya bisa dipasang akun yang sama (pola §15.4
   butir 2). K29 (PRD Q48): uji nyata memakainya pada build yang dirilis, jadi ia ada di app yang sampai ke pengguna
   dan membuat prarilis ikut terbaca. Host-nya dibatasi daftar izin, tetapi ia bisa menunjuk repo lain di host itu.
   Yang bisa memasang variabel lingkungan di akun itu sudah bisa menjalankan kode di sana.

### 16.6 Batasan v1.3.3
- Versi 1.3.2 ke bawah tidak punya pembaru: pindah ke 1.3.3 dengan tangan.
- Hanya rilis terbaru. Tidak bisa memilih versi dan tidak bisa menurunkan; mundur = `Sidekick.app.old`, satu
  generasi, yang ditimpa pembaruan berikutnya.
- Rilis yang macOS minimumnya di atas mesin itu ditolak dengan teks; mesin itu tinggal di versi lama.
- Akun yang tidak bisa menulis `/Applications`, app yang dipasang di tempat lain, dan app yang dijalankan dari
  folder unduhan hanya mendapat pemberitahuan dan tautan unduh.
- Mesin yang CLI-nya dari repo (PRD Q47, K29): tombol Pasang di app mengganti bundel; `sidekick update` dari CLI
  repo tetap menolak. Di sana `watch` dan CLI di PATH tidak ikut diperbarui, jadi versi app dan versi CLI yang
  dipakai `watch` bisa berbeda sampai `git pull`.
- Tanpa `watch`, host hanya memeriksa selama app jalan, dan worker yang tertunda tidak diselaraskan sendiri (U87).
- `watch` yang dimulai ulang mengeluarkan sesi web HP (temuan 12).
- Jatah API dibagi per alamat IP (temuan 1): di jaringan yang jatahnya habis pengecekan gagal dan dicoba lagi.
- Worker yang memperbarui dirinya lebih dulu menjadi lebih baru dari host; host tidak menurunkannya (PRD Q54; K29:
  hanya lewat `sidekick update` di Terminal worker, app worker tidak memasang).
- Tukar satu langkah butuh `/usr/bin/ruby` dan volume yang mendukungnya (temuan 13); tanpa itu dipakai dua
  pemindahan, dengan sekejap tanpa `Sidekick.app` (PRD Q55, K29).
- Pemasangan menunggu selama ada job `run` di host, tanpa batas waktu; `--force` melewatinya (U90, K29).
- Host yang dipasangi build lokal bernomor lebih tinggi ikut menyalinnya ke worker (PRD Q50, K29); mematikannya:
  `update.syncWorkers` `false`.
- Belum diuji di macOS 14 dan 15.

## 17. v1.3.3: warna kuota menurut sisa (R106–R108)
PRD K30 (04-12). Hanya tampilan: app dan halaman web. CLI, `board.json`, `quota.json`, config, dan Telegram tidak
berubah. Rancangan di bawah usulan penyusun; belum ada kode. Dibangun dan dirilis di 1.3.3 pada 04-12; nilai
`caution` terang dan warna ikon di sel berubah oleh review desainer (§18.1, DBD §19).

### 17.1 Temuan penyusun (04-12; baca kode pada `d12986d`, dan bundel 9router lokal; tidak ada yang dijalankan)
1. App: angka dan batang tiap jendela digambar di satu tempat, `WindowCell` (`app/Sources/Quota.swift:258`).
   Pemakainya satu, `SourceRow` (`:170`), dalam panel Kuota yang sama untuk host dan worker. Warna angka di `:264`
   (redup `text2`, habis `fail`, di bawah ambang `warn`, selain itu `text`); isi batang di `:278`.
2. Redup di app = sumber gagal dibaca atau data lama (`:161`). Sumber perlu login dan perlu izin ditulis CLI tanpa
   jendela (`cli/sidekick:1454`), jadi tidak ada sel untuk diwarnai.
3. Ringkasan hanya memuat satu kalimat per sumber yang di bawah `quota.lowPct` atau habis
   (`app/Sources/Model.swift:750`), digambar `warn` seperti butir lain (`app/Sources/Window.swift:143`). Tidak ada
   batang atau angka per jendela di sana.
4. Web: sel jendela dibuat di `cli/web/index.html:621`–`622` dengan kelas `out` atau `low`; warnanya di `:134`–`138`.
   Sel sumber yang gagal dibaca tidak diredupkan (tidak ada kelas untuk itu). Sumber yang baik selain milik host,
   dan sumber berdata lama, dilipat jadi satu kalimat (`:603`–`604`).
5. `board.json` sudah membawa `usedPct` tiap jendela dan `lowPct`; tidak ada field baru yang dibutuhkan.
6. Pembulatan hari ini tidak sama: app membandingkan sisa tak bulat dengan `quota.lowPct` lalu menulis angka bulat
   (`Quota.swift:263`, `:271`); web membulatkan dulu (`index.html:621`). Sisa 9,6 jadi bertanda di app dan tidak di
   web, dan keduanya menulis 10%. Selisih ini sudah ada sebelum K30 dan tidak diubah di sini.
7. 9router 0.5.123 (bundel dashboard, halaman kuota): sisa dibulatkan dan tidak boleh negatif, lalu `>70` hijau,
   `>=30` kuning, selain itu merah. Baris saldo kredit biru. Yang dibaca berkas hasil build, bukan sumbernya.

### 17.2 Rancangan (usulan penyusun)
- U91 Pita. Fungsi murni dari sisa bulat n (0 sampai 100, yaitu angka yang tampil): di bawah 30 → `fail`; sampai
  70 → `caution`; selain itu `ok`. Dihitung dari angka bulat supaya angka dan warnanya tidak pernah berselisih, dan
  supaya sama dengan 9router. Urutan: redup dulu (`text2`), baru pita. Tidak ada ambang di config.
  Kata Habis dan batang kosong bergaris tetap menurut aturan yang ada (DBD D-22), tidak menurut pita. Aturan itu
  hari ini berbeda di sisa antara 0 dan 0,5: app menulis 0% sisa, web menulis Habis (pola temuan 6). Keduanya `fail`.
- U92 Pemakaian.
  - App: dua token baru di `app/Sources/Theme.swift` (nilai DBD §17); di `WindowCell` warna angka dan isi batang =
    pita. Redup tetap seperti sekarang. Ikon di sel tetap mengikuti `quota.lowPct` dan habis; baris keadaan sumber
    (DBD D-24) tidak disentuh. Label VoiceOver tidak berubah.
  - Web: `--ok` dan `--caution` di blok terang dan gelap; kelas pita di sel jendela menggantikan warna kelas `low`;
    ikon tetap dari `low` dan `out`. Sel sumber yang gagal dibaca mendapat kelas redup, yang hari ini tidak ada.
- U93 Yang tidak disentuh: `cli/sidekick`, `board.json`, `quota.json`, pesan Telegram (U74), `quota.lowPct` dan
  artinya (U59), keadaan sumber dan angka di sidebar, Ringkasan (PRD Q56), lipatan web (PRD Q57).

### 17.3 Butir uji
- AC75 dan AC78 lewat selftest app (pola yang ada: `precondition` di `app/Sources/Model.swift`, dijalankan
  `app/build.sh`): tabel pita, dan kontras tiap token terhadap `surface`, `canvas`, dan `raised` dihitung dari nilai
  di `Theme.swift`, supaya nilai yang diganti nanti tetap dicek.
- AC76 lewat cek teks di `cli/tests/cli.sh`: `--ok` dan `--caution` ada di kedua blok dan nilainya sama dengan
  `Theme.swift`. `cli/tests/cli.sh` tidak menjalankan JavaScript halaman itu (tidak ada pemanggil mesin JS di
  dalamnya), jadi aturan pita di web tidak punya tes otomatis.
- SEBAGIAN T-41 (desainer menilai tangkapan build 04-12; §18.1 dan DBD §19). Rancangan semula (maintainer): uji visual dari tangkapan. App host dan app worker dalam mode demo, dan halaman web;
  terang dan gelap; EN dan ID. Data demo yang ada (`app/Sources/Demo.swift:147`–`152`) sudah memuat sisa 78 (`ok`),
  52 dan 36 (`caution`), 19 (`fail` tanpa ikon), 9 (`fail` dengan ikon), dan satu worker mati berdata lama
  (redup). Belum ada di data itu: sisa 0, dan sumber gagal dibaca dengan angka terakhir. Lulus kalau: tiap sel
  memuat piksel tokennya dan tidak memuat piksel token pita lain; sel redup tidak memuat `ok`, `caution`, atau
  `fail`; kontras angka terhadap latarnya, diukur dari tangkapan, ≥ 4,5:1 di kedua mode; web sama dengan app untuk
  data yang sama. Cara menangkap web mengikuti review build v1.3; penyusun tidak membaca alat tangkapnya.

### 17.4 Batasan
- Ambang 70 dan 30 tertanam di kode app dan di halaman web, di dua tempat; tes yang mengikat keduanya hanya nilai
  token, bukan aturan pitanya.
- Merah tidak berarti ada peringatan: dengan `quota.lowPct` 10, sisa 10 sampai 29 merah tanpa tanda dan tanpa
  pesan. `quota.lowPct` di atas 30 memberi tanda pada angka kuning atau hijau.
- Web hanya menampilkan sel untuk sumber yang tidak dilipat.
- Nilai token usulan penyusun; desainer bisa menggantinya (DBD D-38).

## 18. Susulan 1.3.3 dan 1.3.4, dan v1.3.5 (R109–R121)
§18.1 = yang sudah dirilis dan hasil uji 04-12. §18.2 sampai §18.6 = v1.3.5 (PRD K31): pokok butir 1 dan 2 PRD
§41.2 disetujui pemilik, cara kerjanya rancangan penyusun, belum ada kode. Rujukan baris = `cli/sidekick` pada
`a4b5500`. PRD K32 (05-12): Q58 sampai Q65 dijawab dengan usulnya (keputusan maintainer atas izin umum pemilik,
bukan jawaban pemilik per butir). Yang dibangun usul itu, bukan bawaan amannya; butir yang berubah karena itu
bertanda K32, dan rancangan barunya U105 sampai U108.
K33 (05-12, PRD §42): v1.3.5 dibangun dan dirilis 05-12 (tag pada `25fa62c`), jadi kalimat belum ada kode di atas
tidak lagi berlaku; selisih rancangan ini dengan build itu belum ditulis. Hasil uji nyata 05-12 ada di §18.2 butir
19 sampai 22 dan §18.4, dan satu perbaikan untuk v1.3.6 di U109. Butir yang berubah karenanya bertanda K33.
K34 (05-12, PRD §42.2): PRD Q67 dijawab pemilik, dan U109 diperluas dari perpindahan alasan `job` ke `on-battery`
menjadi setiap pelepasan `disablesleep` dari 1 ke 0 di baterai dengan lid tertutup. Butir yang berubah karenanya
bertanda K34; teks K33 tidak dihapus.

### 18.1 Yang dirilis sesudah §16 dan §17 ditulis
- 1.3.3 (tag pada `fecfbc1`): §16 dan §17 dibangun (T61–T63, T65, T66, T70, T71), lalu empat temuan wajib desainer
  diperbaiki (`4430799`). Nilai token dan dua aturan §17 yang berubah karenanya: DBD §19.
- 1.3.4 (`a7923d0`, PRD R109 dan R110): `cmd_find_vpn` (`:2529`) dan baris `vpn path` di `cmd_doctor` (`:2634`).
  `reach` (`:134`) tidak berubah: ia sudah mencoba `cable`, `lan`, lalu `vpn`; yang kurang hanya pengisi
  `workers[].vpn`. Kontraknya: BSD §11.1.
- Hasil uji 04-12 (catatan uji di luar repo):
  - T-37, jalur CLI: host 1.3.2 → 1.3.3 dalam 9 dtk, tukar satu langkah, PID app berganti, `Sidekick.app.old`
    berisi 1.3.2, tanda tangan lulus, web menjawab 200. Belum: tombol Pasang dari app, jalan dua pemindahan, dan
    butir `watch` serta izin macOS di daftar T-37.
  - T-38, butir (c): worker yang tadinya tak terjangkau diselaraskan tanpa klik lewat `vpn` pukul 21:37. Butir
    (a), (b), (d), dan (e) tidak disebut di catatan itu.
  - T-41: desainer mengukur warna dari tangkapan app dan web (DBD §19). Tangkapan cek ulang sesudah perbaikan ada;
    hasil cek ulangnya tidak tertulis di berkas review yang dibaca penyusun.
  - T-39 dan T-40: tidak ada catatannya di bahan yang dibaca penyusun.
  - Uji semua perintah 1.3.4 lewat `vpn`: PRD §40. Lima kelakuan yang salah di sana menjadi R111 sampai R118.

### 18.2 Temuan penyusun (04-12; baca kode dan log uji; spike lokal di folder sementara, tanpa jaringan: ukuran kiriman dengan dua rsync, berkas renggang, hitungan `jobs` dengan `plutil`, dan `column` dengan teks karangan)
1. `cmd_awake` (`:1973`): sesudah cek setelan, aturan, `push`, `quit`, `stale`, dan `off`, ia membaca
   `pmset -g batt`; di bawah 20% tanpa `'AC Power'` → `battery` (`:1999`), selain itu `want` 1, `on` (`:2002`).
   Daya hanya dipakai untuk pengaman 20%. Di Mac tanpa baterai baris pertama `pmset -g batt` tetap menyebut
   `'AC Power'` (dibaca di host).
2. `~/.sidekick/running.json` di worker ditulis host saat job mulai, selesai, `claim`, dan `release` (`wput`,
   `wpush`), tidak di antaranya. Selama satu job panjang berkas itu menua.
3. `plutil -extract jobs raw` atas berkas berbentuk itu mengembalikan jumlah isi `jobs` (spike: 2 dan 0), jadi
   worker bisa menghitung job tanpa `jq`.
4. `worker.keepAwake` = `caffeinate -s -w <pid app>` (`app/Sources/Model.swift`, `holdAwake`). Menurut halaman
   manualnya `-s` hanya berlaku saat tersambung listrik, dan `-i` menahan tidur menganggur. `run` membungkus jobnya
   dengan `caffeinate -i` (`:444`); job `claim` tidak dibungkus. Efek keduanya saat lid ditutup belum pernah
   terukur (T-25).
5. Pembaca kesehatan menganggap `keepAwake` true kalau ada `caffeinate` berbendera `-s` (`:1574`), dan `sleepAuto`
   true kalau `awake.json` muda dan `reason`-nya `on` atau `push` (`:1578`).
6. `cmd_run`: kirim = `mkdir` lalu `rsync -a --delete` dengan exclude (`:421`); gagal → `sync-failed`, job jalan
   di host, dan tidak ada yang dihapus di worker (`:423`). Untuk `sync-failed` dua baris tercetak: baris itu
   sendiri dan baris umum `no worker available` (`:428`).
7. `run` yang diberi INT, TERM, atau HUP keluar 130 (`:437`; kapan `trap` itu jalan: temuan 18); `finish` (`:368`) melepas slot dan menulis ulang
   `running.json`, tetapi tidak menghentikan proses di worker dan tidak menyentuh folder kerja. Job dijalankan
   lewat `ssh -n` tanpa terminal; menurut bacaan penyusun proses di worker karena itu tidak mendapat sinyal saat
   ssh di host mati. Itu belum diuji (T-45 butir (b)); yang teramati 04-12 hanya folder yang tertinggal.
8. Saat ssh putus (kode 255) hasil tetap dicoba ditarik; berhasil → folder dihapus (`:451`); gagal → folder
   disimpan dengan pesan (`:454`).
9. Ukuran kiriman bisa dihitung tanpa jaringan: `rsync -a --dry-run --stats` dengan exclude yang sama ke folder
   kosong mencetak `Total file size`. Spike: 4 096 000 dari 13 MB yang 9 MB-nya di `node_modules`; tidak ada yang
   tertulis di tujuan; berkas renggang 50 MB terhitung 52 428 800 walau 0 KB di disk. Bentuk barisnya berbeda:
   `/usr/bin/rsync` (openrsync) menulis `4096000 B`, rsync 3.5.1 menulis `4,096,000 bytes` (keduanya dijalankan
   di host atas folder karangan yang sama). Di shell penyusun
   `rsync` adalah openrsync, sedangkan log uji 04-12 memuat `sender=3.5.1`; jadi kedua bentuk harus terbaca.
   Repo ini (624 entri, sekitar 31,5 juta byte; diukur dua kali selama revisi ini) terukur dalam 0 dtk.
10. `pick` (`:292`) tidak mencari jalur untuk kandidat yang slotnya penuh, jadi jalur worker yang sedang sibuk
    tidak diketahui saat `run` memutuskan antre.
11. Tiap perintah mencari jalur sendiri lewat `wstate` → `reach`, dengan `ConnectTimeout=3` (`:13`); satu kali
    gagal di semua jalur langsung ditulis `off unreachable` (`:182`) dan `tools` melewati worker itu (`:703`).
    Menurut halaman manual `ConnectTimeout` mencakup sambungan dan jabat tangan awal. Ssh lewat `vpn` terukur 1,5
    sampai 2,5 dtk per perintah. Bahwa batas 3 dtk itu sebab kejadian di PRD §41.1 butir 5 belum terbukti.
12. `sshfix` (`:2577`) memetakan `Could not resolve` ke saran menambah Host tanpa melihat apakah Host ada.
    `ssh-test` tidak membaca config Sidekick, jadi ia tidak tahu nama worker. Baris `ssh` yang gagal di `doctor`
    (`:2629`) hanya muncul kalau semua jalur gagal, dan perbaikannya dihitung dari galat alias LAN saja.
13. `doctor`: baris `mount` gagal kalau share tidak ter-mount, di jalur apa pun, dengan perbaikan berisi
    `share.url` apa adanya (`:2639`); perbaikan baris `port` memakai nama `.local` host (`:2644`). Baris `ssd` yang
    sama menjadi masalah di `watch` (`:2219`).
14. `cmd_usage` (`:1323`): baris judul dan tabel masuk satu `column -t`. Judul 45 huruf, kolom MODEL mulai di
    kolom 48 (diukur di host dan di log uji). Spike dengan teks karangan dan nama provider 11 huruf: judul di luar
    `column` → kolom MODEL mulai di kolom 14, tepat dua spasi sesudah isi terpanjang.
15. Kalimat kepala Kuota: `app/Sources/Quota.swift:77`. Halaman web tidak punya kalimat itu; kalimat lipatannya di
    `cli/web/index.html:340` dan `:395`.
16. Temuan B-5 sampai B-10: tidak ada commit sesudah `4430799` yang menyebutnya. B-5, B-7, dan B-9 terlihat belum
    berubah di kode; B-6, B-8, dan B-10 tidak dicek baris demi baris.
17. Tiruan `rsync` di `cli/tests/fake-bin/` 15 baris dan tidak mengenal `--stats`.
18. Spike dengan `/bin/bash` 3.2.57: TERM yang dikirim ke shell saja, selagi shell itu menunggu perintah depan,
    baru menjalankan `trap` sesudah perintah itu selesai (4 dtk pada perintah 4 dtk); dengan perintah di latar dan
    `wait`, `trap` jalan seketika (1 dtk). `run` menjalankan ssh job sebagai perintah depan (`:444`), jadi TERM
    yang hanya mengenai proses `run` baru berakibat sesudah job selesai. Ctrl-C mengenai seluruh grup proses,
    dan pemanggil MCP mengirim TERM ke grup (`:2722`). Komentar di kode itu sendiri (`:2717`) menyebut perintah di
    worker bisa terus jalan sesudah ssh-nya dimatikan.

Temuan uji nyata 05-12 (K33; dari catatan uji di luar repo, tidak diukur ulang penyusun). Satu MacBook sebagai
worker, di luar LAN, jalur `vpn`, memakai baterai. Jam = WITA.
19. Sesudah job selesai di baterai dengan lid tertutup, worker tidak tidur. Lid ditutup sekitar 08:58 selagi job
    5 menit jalan; job selesai 09:02:52. Pada 09:08:30 `awake.json` berisi `on-battery`,
    `want` 0, dan `sleepDisabled` false, lid masih tertutup, dan log `pmset` tidak memuat baris masuk tidur sejak
    08:56:50; `tailscale ping` dijawab 09:05:12 dan 09:08:20. Baterai 77% → 75% dalam kira-kira 20 menit.
    Daftar penahan `pmset` pada 09:08:30 masih memuat penahan powerd bernama lidopen dan penahan selama layar
    menyala, keduanya berumur 11 menit 42 dtk, jadi dibuat sebelum lid ditutup.
    Penjelasan di catatan uji dan PRD K33: lid ditutup saat `disablesleep` 1, dan saat nilai kembali 0 macOS
    tidak menilai ulang lid yang sudah tertutup. Yang terukur gejalanya, satu kali; nilai `disablesleep` pada
    saat lid ditutup tidak dibaca, dan penjelasannya bacaan atas gejala itu, bukan dari dokumentasi Apple.
20. `pmset sleepnow` tanpa sudo, dipanggil lewat ssh dalam keadaan butir 19 (09:23:06, lid tertutup, baterai 75%):
    keluar 0 dengan `Sleeping now...`; `tailscale ping` 09:23:48 tidak dijawab. Satu percobaan.
21. `caffeinate -s` milik `worker.keepAwake` tidak menahan tidur lid di baterai. Uji sunyi 08:48:44 sampai
    08:51:44 (lid ditutup, baterai, tanpa job, app worker jalan dengan penahan `-s`, tanpa ssh dari penguji): tiga
    `tailscale ping` tidak dijawab. Pembandingnya dengan app worker ditutup (08:42:54 sampai 08:45:54): sama, dan
    log `pmset` 08:42:37 mencatat `Clamshell Sleep`. Dua pengamatan sebelumnya yang tampak sebaliknya (08:02 dan
    08:18, worker tetap terjangkau) dibuat selagi penguji memanggil ssh berkala; catatan uji menyimpulkan itu dan
    DarkWake dari sesi dicolok sebagai sebabnya. Kecurigaan bahwa `caffeinate -s` menahan gugur; cocok dengan
    temuan 4.
22. Bacaan penyusun, belum diuji: perpindahan `on` → `on-battery` dengan lid tertutup mungkin bergejala sama.
    Pada pengamatan 08:18 di butir 21 lid ditutup 08:14:39 selagi dicolok (log: `Clamshell Sleep` masuk DarkWake,
    jadi saat itu tidur belum ditahan), `disablesleep` terbaca 1 pada 08:15:25, charger dicabut, lalu 0 dan
    `on-battery` pada 08:18:34. Menurut catatan uji DarkWake itu bertahan sampai lid dibuka 08:37:04 dan mencabut
    charger tidak melanjutkannya ke tidur penuh. Selama itu penguji memanggil ssh (tercatat 08:18 sampai 08:21 dan
    08:32 sampai 08:33), dan catatan uji menyebut ssh serta DarkWake itu sebagai sebabnya; pengaruh `disablesleep`
    yang sempat 1 tidak terpisah dari keduanya. Kalau ikut berperan, worker yang dicabut dari charger lalu dibawa
    tanpa membuka lid juga tetap bangun, dan U109 tidak menutupnya (PRD Q67; uji T-48 butir (c)).
    K34: U109 sekarang menutupnya (charger dicabut dengan lid tertutup → ditidurkan). Dugaannya sendiri tetap
    belum terukur, dan dengan worker 1.3.6 tidak lagi terukur lewat T-48 butir (c): worker itu ditidurkan apa pun
    sebabnya.

### 18.3 Rancangan (usulan penyusun)
- U94 Tidur menurut daya (R111, R113). Di `cmd_awake`, cabang terakhir menjadi, berurutan: `pmset -g batt` gagal
  atau di bawah 20% tanpa charger → `battery` seperti sekarang (dua siklus); tersambung listrik → `want` 1, `on`;
  daftar job tidak kosong → `want` 1, `job`; selain itu `want` 0, `on-battery`. Cabang sebelum itu tidak berubah.
  Daftar job = jumlah isi `jobs` di `~/.sidekick/running.json` (temuan 3) kalau berkas itu lebih muda dari 10
  menit; selain itu nol. Supaya berkas itu tidak menua selama job panjang, host menulisnya ulang tiap siklus
  status, di ssh yang sama dengan `switch.json` (`:610`). `awake.json` menambah `ac` dan `jobs`, diisi di semua
  cabang (BSD §11.3). Akibat: pengaman 20% kini hanya berpengaruh selama ada job di baterai, karena tanpa job
  nilainya sudah 0.
- U95 `worker.keepAwake` (R112; cara pasti PRD Q58; K32: Q58 dijawab, cara di bawah berlaku). `caffeinate -s -w <pid>` tetap dipegang seperti sekarang
  selama setelan menyala; di baterai ia memang tidak berlaku (temuan 4), jadi bagian hanya saat dicolok sudah
  terpenuhi tanpa perubahan. Tambahannya: app worker membaca `ac` dan `jobs` dari `awake --json` yang sudah ia
  panggil tiap siklus, dan selama `ac` false dan `jobs` di atas 0 ia memegang penahan kedua,
  `caffeinate -i -w <pid>`; penahan itu dilepas saat daftar job kosong atau charger terpasang. Pembaca kesehatan
  tidak berubah (`keepAwake` = ada `caffeinate` berbendera `-s`), jadi teks kartu yang ada tetap benar; teks baru
  untuk baterai dengan job dihitung kartu dari `battery.ac` dan jumlah job worker itu. U78 tidak berubah: setelan
  ini tidak digabung dengan U94.
- U96 Alasan di host (R113). Pembaca kesehatan menambah `reason` dari `awake.json` yang muda; dokumen kesehatan
  membawanya sebagai `sleepReason`, dan `sleepAuto` true untuk `on`, `push`, dan `job`. Baris teks
  `sidekick health` menambah `sleep <alasan>`. Kartu memetakan alasan ke teks (AFD §23). Kunci Telegram tidak
  berubah. K32 (Q59): kuncinya tetap, tetapi isi pesan `<nama>:off` dan petunjuk kartu bertambah (U107).
- U97 Ukur kiriman (R114). Di `cmd_run`, sesudah worker terpilih dan hanya kalau jalurnya `vpn` dan
  `run.vpnMaxMB` bukan 0: ukur menurut temuan 9 ke folder kosong sementara di `state/`, ambil angka di baris
  `Total file size` dengan membuang semua yang bukan angka. Di bawah `run.vpnMaxMB` × 1 048 576 → lanjut seperti
  sekarang. Selain itu, atau kalau ukuran tidak terbaca: slot dilepas, satu baris pesan (BSD §11.4), job jalan di
  host dengan `pick` `vpn-large`; baris umum `no worker available` tidak dicetak. Tepat di ambang = tidak dikirim
  (bacaan penyusun atas kata di bawah 50 MB). Sebelum antre: kalau semua kandidat yang ditunggu berjalur `vpn`
  menurut `state/path/` (U100) dan kiriman tidak di bawah ambang → langsung host, tanpa menunggu slot. Kandidat
  lain yang bukan `vpn` tidak dicoba (bawaan aman PRD Q64). K32 (Q64) MENGGANTI kalimat terakhir ini: U106.
- U98 Folder kerja (R115). Perintah ssh job mencatat PID shell-nya di `~/.sidekick/work/<nama>.pid`, di samping
  folder kerja dan bukan di dalamnya, supaya tidak ikut ditarik ke host. Kirim, ssh job, dan tarik dijalankan di
  latar lalu ditunggu, supaya sinyal ke `run` langsung ditangani (temuan 18). Menurut tahap saat run berakhir:
  - kirim gagal atau diputus selagi kirim → folder dihapus (isinya salinan berkas host);
  - diputus selagi job jalan → ssh job di host dihentikan, proses di worker dihentikan lewat PID tercatat (pola
    `:1191`: proses itu dan anak langsungnya), hasil ditarik seperti di akhir job, lalu folder dihapus (PRD Q65);
  - tarik gagal atau diputus selagi tarik → folder disimpan dengan pesan, seperti sekarang;
  - worker tak terjangkau saat folder tanpa hasil harus dihapus → jalurnya ditulis ke `state/cleanup/<worker>`
    dan dihapus di siklus status berikut yang menemukan worker itu menyala tanpa job dari host ini. Run baru ke
    folder yang sama mencabut barisnya dulu.
  Berkas PID dihapus bersama foldernya. Sesudah run terputus folder dihapus seluruhnya, termasuk nama di
  `syncExclude` (bawaan aman PRD Q61). K32 (Q61) MENGGANTI kalimat terakhir ini: di tiap butir di atas dihapus
  berarti pembersihan yang sama dengan akhir job sukses (`:451`), yang meninggalkan nama di `syncExclude`; folder
  yang sesudah itu kosong ikut hilang, yang masih berisi nama itu tetap ada. Baris di `state/cleanup/` dijalankan
  dengan pembersihan yang sama, bukan `rm -rf` atas seluruh folder. K32 (Q65): penarikan hasil sebagian di butir
  kedua berlaku.
- U99 Perbaikan ssh (R116). `sshfix`, untuk `Could not resolve`: kalau `ssh -G <alias>` memberi `hostname` yang
  bukan alias itu sendiri, Host ada dan yang gagal nama tujuannya → perbaikan menyebut nama itu dan
  `sidekick find-vpn <worker>` (BSD §11.6). `find-vpn` sendiri yang memakai alias vpn yang sudah ada, mencarinya,
  atau meminta alamat kalau semua jalur mati (`:2538`). Selain itu saran menambah Host seperti sekarang. Spike
  lokal: untuk alias tanpa Host `ssh -G` mengembalikan `hostname` = alias itu sendiri. Batasnya: Host yang ada
  tetapi tanpa `HostName`, atau yang `HostName`-nya sama dengan aliasnya, terbaca sebagai tidak ada dan tetap
  mendapat saran lama. Di
  `doctor`, worker yang sudah punya `workers[].vpn` dan tetap tak terjangkau di semua jalur mendapat perbaikan
  yang menyebut worker itu mati, tidur, atau Tailscale-nya putus.
- U100 Satu sumber jalur (R118). `reach` menulis `state/path/<worker>` tiap berhasil. Perintah yang menentukan
  jalur (`check`, `status`, `doctor`, `run`, `claim`) tetap mencoba urutan penuh, supaya worker yang pulang
  kembali ke `cable` atau `lan`. Perintah lain mencoba jalur tercatat lebih dulu kalau catatannya lebih muda dari
  dua kali `pollSeconds`, lalu urutan penuh. Kalau worker tercatat menyala dalam jangka itu dan semua jalur
  gagal: satu percobaan ulang ke jalur tercatat dengan `ConnectTimeout` 8 dtk sebelum `off unreachable` ditulis.
  Penolakan kunci tidak diulang (U64 tetap). Angka 8 dan jangka dua siklus = angka penyusun, ditinjau sesudah
  T-46.
- U101 `doctor` di jalur `vpn` (R117). Baris `mount` menjadi peringatan kalau jalur worker `vpn`; alamat di
  perbaikan baris `mount` dan `port` diganti nama atau alamat Tailscale host, dibaca dari `tailscale` di host
  (dicoba di host, baca-saja: `tailscale ip -4` memberi alamat di stdout dan satu baris peringatan versi di
  stderr, yang harus dibuang; `tailscale status --json` memuat `Self.DNSName`, terbaca dengan `plutil`);
  tidak terbaca → perbaikan tanpa alamat. Di jalur `cable` dan `lan` tidak ada yang berubah. Masalah `ssd` di
  `watch`: PRD Q63 (K32: dijawab, U108).
- U102 `usage` (R119). Baris judul dicetak sendiri; hanya tabel yang masuk `column -t`.
- U103 Kalimat Kuota (R120). Satu kalimat di `Quota.swift` (AFD §23) dengan angka `quota.lowPct`; halaman web
  tidak punya kalimat itu dan tidak ditambah.
- U104 Temuan desainer (R121): B-5 sampai B-10 menurut DBD §19. B-5 mengubah syarat lipat dan angka kalimat
  lipatan di halaman web; yang lain hanya app, kecuali B-8 (web).
- U105 Batas waktu kirim lewat `vpn` (R114; K32, Q62). Kiriman (`:421`) dibungkus `cap 120`, pembungkus yang sudah
  ada (`:9`), hanya kalau jalur worker `vpn`. Dihentikan oleh batas itu → folder dibersihkan (U98), slot dilepas,
  satu baris pesan (BSD §11.4), job jalan di host dengan `pick` `vpn-slow`; baris umum `no worker available` tidak
  dicetak dan kandidat lain tidak dicoba (kata usul Q62 apa adanya). Tanda dihentikan = kode keluar `cap`. Spike
  di host: kiriman yang dihentikan `/usr/bin/timeout` keluar 124, dengan openrsync maupun rsync 3.5.1; jalur
  cadangan `cap` (alarm perl) keluar 142. Kode lain = `sync-failed` seperti sekarang. Spike kedua, dengan shell
  jarak jauh tiruan: kedua rsync meneruskan kode keluar shell itu (124 → 124, 255 → 255), jadi 124 tanpa batas
  waktu hanya muncul kalau ssh sendiri keluar 124. Akibat terburuknya label `vpn-slow` untuk kiriman yang gagal
  karena hal lain, dan job tetap jalan di host. Tes memakai `SIDEKICK_TIMEOUT` yang sudah dibaca `cap`. Penarikan
  hasil tidak dibatasi. Bisa tidaknya batas ini diubah atau dimatikan: PRD Q66; bawaan amannya selalu berlaku di
  jalur `vpn`, juga dengan `run.vpnMaxMB` 0.
- U106 Kandidat lain (R114; K32, Q60 dan Q64). Worker terpilih berjalur `vpn` dan kiriman tidak di bawah ambang →
  slotnya dilepas, worker itu dikeluarkan dari kandidat run ini, dan pemilihan diulang dengan aturan yang ada
  (`pick`, `:292`, lalu antre R85 kalau sisanya penuh). Ukuran diukur sekali per run. Tidak ada kandidat tersisa
  yang menyala → host dengan `pick` `vpn-large` dan satu baris pesan, juga kalau `pick` sendiri akan menulis
  `all-off`. Dengan `--on` kandidatnya satu, jadi langsung host (Q60); dengan `--tag` aturan yang sama atas worker
  bertag itu. Bacaan penyusun atas kata hanya kalau tidak ada: kandidat bukan `vpn` yang penuh ditunggu seperti
  biasa, tidak dilewati. Aturan sebelum antre di U97 tetap: kalau semua kandidat berjalur `vpn`, langsung host.
- U107 Tak terjangkau sesudah baterai tanpa job (R113; K32, Q59). Sumber keadaan terakhir = `sleepReason` di
  `state/health/<nama>.json`, yang untuk worker `off` menyimpan pembacaan terakhir (U96; `hjson`, `:1585`). Di
  `watch`, pesan kunci `<nama>:off` (`:2218`) mendapat baris kedua kalau `sleepReason` worker itu `on-battery`.
  Kuncinya tidak berubah, jadi tetap satu pesan per kejadian (R25). App host: baris masalah worker di S16
  (`app/Sources/Workers.swift:285`) membaca field yang sama dan menaruh kalimat itu di depan petunjuknya (AFD
  §23). `state/switch/<nama>`, `status --json`, dan halaman web tidak berubah.
- U108 `ssd` di jalur `vpn` (R117; K32, Q63). Di `watch`, kunci `<nama>:ssd` (`:2219`) hanya dipasang kalau `path`
  worker itu bukan `vpn`. App host: masalah SSD di Ringkasan (`app/Sources/Model.swift:736`) dan baris SSD bersama
  (`app/Sources/App.swift:468`) melewati worker berjalur `vpn`; baris itu menulis tidak di-mount di jalur vpn (AFD
  §23). Field `ssd` di `status --json` tidak berubah. Worker yang pulang ke `cable` atau `lan` dengan share masih
  belum ter-mount → kunci dan pesan seperti sekarang.
- U109 Tidur sesudah job di baterai dengan lid tertutup (R122; K33; v1.3.6). Di `cmd_awake`, sesudah nilai
  `disablesleep` diterapkan: kalau `reason` siklus ini `on-battery`, `reason` di `awake.json` sebelumnya `job`, dan
  `ioreg -r -k AppleClamshellState -d1` memuat `"AppleClamshellState" = Yes`, maka `awake.json` ditulis dan
  keluaran dicetak seperti biasa, lalu `pmset sleepnow` dipanggil satu kali, tanpa sudo. `reason` tetap
  `on-battery`: tidak ada nilai `reason`, field, kunci config, atau teks baru, jadi host dan app 1.3.5 membaca
  worker 1.3.6 tanpa perubahan. Tidak dipanggil: saat tersambung listrik (`reason` `on`), saat lid terbuka, di
  siklus berikutnya (`reason` sebelumnya sudah `on-battery`), saat pelepasan gagal (`failed`), dan di Mac tanpa
  lid (kunci itu tidak ada; dibaca di host: nol baris). Dua yang terakhir bacaan kode, tanpa tes. Juga tidak
  pernah dengan setelan mati atau tanpa aturan R91: alasan `job` dan `on-battery` hanya ada di jalur itu, dan
  hanya di sana `disablesleep` pernah 1 oleh Sidekick. Kode keluar `awake` tidak bergantung pada hasil
  `pmset sleepnow`. Dasar: temuan 19 dan 20. Tanpa perubahan di app: app worker sudah memanggil `awake` tiap
  siklus (U77). Yang tidak ditutup: perpindahan lain dari 1 ke 0 dengan lid tertutup (§18.6, PRD Q67).
  K34 (PRD Q67 dijawab) mengganti syaratnya. `pmset sleepnow` dipanggil kalau tiga hal benar pada siklus itu:
  `SleepDisabled` terbaca 1 di awal siklus dan 0 sesudah nilai diterapkan; `ac` false (baris pertama
  `pmset -g batt` menyebut `'Battery Power'`); dan `ioreg` memuat lid tertutup. `reason` di `awake.json`
  sebelumnya tidak lagi dibaca untuk syarat ini. Yang lewat syarat itu: job terakhir selesai (`on-battery`),
  charger dicabut tanpa job (`on-battery`), pengaman baterai pada siklus keduanya (`battery`; siklus pertama
  hanya mencatat, U77), host tidak terdengar 10 menit (`stale`), saklar dimatikan (`off`), dan `awake off`
  (`quit`). `awake off` punya tiga pemanggil: kait keluar app worker, setelan yang dipindah ke mati, dan `app push`
  kalau app tidak kembali jalan (U57). Ketiganya bacaan kode; yang dijalankan `awake off` sendiri, dengan tiruan
  (§18.4).
  `reason` yang ditulis alasan siklus itu, jadi tidak selalu `on-battery`. Urutannya tetap: `awake.json` ditulis,
  keluaran dicetak, baru `pmset sleepnow`.
  Tidak dipanggil: `ac` true, atau `ac` null (sumber daya tidak terbaca); lid terbuka; siklus berikutnya (nilai
  di awal sudah 0); pelepasan gagal (`failed`, nilai tetap 1); `awake off` bertanda `push` (nilai tidak diubah);
  setelan mati atau tanpa aturan R91 (`awake` tidak pernah mengubah nilai); Mac tanpa lid. Nilai 1 yang dipasang
  di luar Sidekick tidak dibedakan: kalau `awake` yang melepasnya di baterai dengan lid tertutup, worker ikut
  ditidurkan (§18.6). Dari daftar tidak dipanggil itu, setelan mati, tanpa aturan, dan Mac tanpa lid adalah
  bacaan kode; sisanya punya cek (§18.4).

### 18.4 Butir uji
Otomatis (`cli/tests/cli.sh`, pola yang ada): AC81, AC83 sampai AC89; sejak K32 juga AC92, AC93, dan tambahan di
AC84, AC85, dan AC87. Tiruan `rsync` diperluas supaya menjawab
`--dry-run --stats` dalam kedua bentuk baris (temuan 9) dan bisa dibuat gagal di tengah kirim; tiruan `ssh` bisa
dibuat gagal sekali lalu berhasil. Selftest app: teks sel Terjaga per alasan, penahan kedua, dan kalimat Kuota
(AC82, AC90).
K33: empat cek untuk U109 (AC94). Tiruan `pmset` mencatat tiap `sleepnow`, dan tiruan `ioreg` menjawab lid
tertutup selama ada berkas penanda di worker tiruan. Di berkas tes keempatnya berlabel T-43, bukan AC94.
K34: tiga cek lagi sesudah keempatnya, berlabel Q67 (AC94 (e) sampai (g)): charger dicabut dengan lid tertutup
tanpa job → satu `sleepnow` lagi; saklar dimatikan selagi job di baterai dengan lid tertutup → satu lagi; hal
yang sama dengan lid terbuka → tidak bertambah. Seluruh `cli/tests/cli.sh` dijalankan penyusun 05-12 pada pohon
kerja itu: 559 cek, nol gagal.
Di luar tes itu penyusun menjalankan 13 cek dengan tiruan berbentuk sama, di luar repo dan tanpa menyentuh
`pmset` asli; semuanya sesuai bacaan kode. Baterai 15% dengan job dan lid tertutup: siklus pertama `battery` dan
nilai tetap 1, siklus kedua nilai 0 dan satu `sleepnow`, siklus ketiga tidak bertambah. Host diam 11 menit
selagi job di baterai → `stale`, satu `sleepnow`. `awake off` di baterai → `quit`, satu `sleepnow`; bertanda
`push` → nilai tetap 1, nol. Pelepasan ditolak sudo → `failed`, nol. Sumber daya tidak terbaca pada 15% →
nilai 0, nol. Host diam saat dicolok dengan lid tertutup → nilai 0, nol. Nilai 1 dari luar Sidekick di baterai
tanpa job → nilai 0, satu `sleepnow`. Dengan `jq` tiruan yang gagal: job selesai → satu `sleepnow`; baterai 15%
tiga siklus → nilai tetap 1 (§18.6). Itu percobaan sekali jalan, bukan tes yang tinggal di repo.
Uji nyata, dengan tangan, tidak di CI. Mengubah daya, lid, atau setelan worker = izin pemilik per langkah:
- LULUS T-42 (05-12; hasil di blok K33 di akhir bagian ini. Rancangan semula: maintainer dan pemilik, di depan worker; setelan otomatis, aturan terpasang, saklar menyala).
  (a) dicolok → `SleepDisabled` 1, `reason` `on`; (b) charger dicabut, tanpa job → 0 dan `on-battery` dalam dua
  siklus; lid ditutup 2 menit → worker tak terjangkau; lid dibuka → kembali `on`; (c) di baterai, job 5 menit
  dikirim → 1 dan `job` dalam satu siklus; lid ditutup selagi job → job selesai dan hasilnya kembali; (d) job
  selesai → 0 dalam dua siklus; (e) dicolok lagi → 1. Dicatat: jam tiap perubahan, persen baterai awal dan akhir,
  teks kartu di host, dan pesan Telegram yang terkirim. K32 (Q59): di (b), sebelum lid ditutup, `sidekick health`
  dijalankan di host (atau ditunggu 5 menit) supaya dokumen kesehatan memuat `on-battery`; pesan tak terjangkau
  diharapkan membawa baris kemungkinan tidur. Diulang sekali dengan lid ditutup langsung sesudah charger dicabut:
  pesan diharapkan tanpa baris itu (batasan §18.6).
- SEBAGIAN T-43 (05-12; hasil di blok K33 di akhir bagian ini. Rancangan semula: maintainer dan pemilik; melengkapi T-25): `caffeinate` dan lid. Setelan tidur worker mati,
  `worker.keepAwake` menyala. Dengan lid ditutup 2 menit: dicolok; di baterai tanpa job; di baterai dengan job.
  Dicatat tidur atau tidak di tiap keadaan. Hasilnya menentukan teks kartu dan jawaban Q58. K32: Q58 sudah
  dijawab; hasil T-43 sekarang hanya menentukan teks kartu dan batasan yang ditulis di sana.
- SEBAGIAN T-44 (05-12: butir (a) dan (b) lulus, hasil di blok K33 di akhir bagian ini. Rancangan semula: maintainer; worker di luar, jalur `vpn`): (a) folder sekitar 5 MB → dikirim, hasil kembali;
  (b) sekitar 49 MB → dikirim; (c) sekitar 60 MB → job mulai di host dalam 5 dtk, `pick` `vpn-large`, satu baris
  pesan, slot kosong; (d) `run.vpnMaxMB` 100 → 60 MB dikirim; (e) worker di LAN, 60 MB → dikirim. Dicatat: lama
  kirim (a), (b), dan (d), dan keluaran `tailscale ping` (langsung atau relay), supaya laju punya konteks. Lama
  (b) adalah bahan Q62. K32 (Q62) mengubah harapan (a), (b), dan (d): dikirim kalau selesai dalam 120 dtk; kalau
  tidak, job mulai di host sekitar 120 dtk sesudah kiriman mulai, dengan `pick` `vpn-slow`, satu baris pesan, dan
  tanpa kiriman tertinggal di worker. Pada laju 04-12 (10 MB tidak selesai dalam 120 dtk) itulah yang terjadi
  untuk (b) dan (d), dan mungkin untuk (a). K32 (Q63): selama worker di jalur `vpn` tanpa mount, tidak ada pesan
  SSD terputus dan app menulis tidak di-mount di jalur vpn. Q64 tidak punya uji nyata selama config host berisi
  satu worker (dibaca 05-12: satu); hanya tes otomatis.
- TERBUKA T-45 (maintainer): (a) kiriman besar dengan ambang 0 diputus selagi kirim → tidak ada folder kerja di
  worker; (b) job `sleep 300` diputus selagi jalan, sekali dengan Ctrl-C dan sekali dengan TERM ke proses `run`
  saja (temuan 18) → prosesnya hilang di worker, tidak ada folder; (c) jaringan
  worker diputus selagi kirim → satu baris di `state/cleanup/`; worker kembali → terhapus dalam satu siklus;
  (d) jaringan diputus sesudah job selesai → folder ada dan pesan menyebutnya. Dicatat juga: apakah cucu proses
  job ikut berhenti. K32 (Q61): tidak ada folder dibaca tidak ada kiriman atau hasil yang tertinggal; nama di
  `syncExclude` boleh tersisa. Karena batas 120 dtk (U105), butir (a) dan (c) diputus sebelum 120 dtk.
- TERBUKA T-46 (maintainer; jalur `vpn`): 200 kali `ssh <alias vpn> true` dengan batas 3 dtk lalu 8 dtk; dicatat
  lama tiap kali dan jumlah gagal. Lalu 50 kali `tools` berturut selagi `watch` jalan: nol baris `skipped`. Kalau
  3 dtk tidak pernah gagal, dugaan temuan 11 gugur dan sebabnya dicari lagi.
- TERBUKA T-47 (maintainer, lalu desainer): tangkapan mode demo, terang dan gelap, EN dan ID: kartu worker dengan
  tiga alasan tidur, setelan worker, kalimat Kuota, dan enam butir B-5 sampai B-10 (DBD §19, D-39). K32: juga
  kartu worker tak terjangkau dengan keterangan kemungkinan tidur (D-39g) dan baris SSD bersama untuk worker
  berjalur `vpn` (D-39i).

Hasil uji nyata 05-12 (K33; catatan uji di luar repo, dan pesan tugas untuk kata lulusnya). Worker: satu MacBook
dengan build 1.3.5, di luar LAN, jalur `vpn` dengan sambungan langsung (97 sampai 192 ms), setelan otomatis,
aturan terpasang, baterai 80% di awal dan 75% di akhir. Jam = WITA.
- T-42 LULUS. (b) di baterai tanpa job → terbaca 0 dan `on-battery` (07:55; lama perpindahannya sejak charger
  dicabut tidak dicatat); lid ditutup 3 menit tanpa ssh dari
  penguji (08:48:44) → tiga `tailscale ping` tidak dijawab. (c) job 5 menit di baterai (07:56) → 1 dan `job`
  dalam satu siklus; selesai di worker 08:01:52, kode keluar 0. Bagian lid ditutup selagi job dijalankan terpisah
  (08:57:52 sampai 09:02:52; di catatan uji bernama T-43): sepuluh detak tiap 30 dtk tanpa celah, lid tertutup di
  akhir, kode keluar 0, hasil kembali ke host 09:02:56, baterai 78% → 77%. (d) job selesai → 0 dan `on-battery`
  pada siklus yang sama (08:01:52). (e) dicolok lagi → 1, `on`, `ac` true (08:15:25); (a) isinya sama dan tidak
  dicatat terpisah. Tidak ada di catatan uji: keadaan worker di host sesudah lid dibuka lagi di (b), teks kartu di host, dan pesan
  Telegram, termasuk dua harapan K32 (Q59). Yang tidak tertangkap butir (d): sesudah job dengan lid tertutup
  nilainya 0 tetapi worker tidak tidur (temuan 19).
- T-43 SEBAGIAN. Yang dijalankan dengan nama itu: lid ditutup selagi job di baterai → job selesai dan hasil
  kembali: LULUS (angkanya di T-42 butir (c)); sesudah job itu worker tidak tidur (temuan 19) → U109. Rancangan
  di atas (setelan tidur worker mati, hanya `worker.keepAwake`) tidak dijalankan apa adanya: setelan tetap
  otomatis dengan aturan terpasang, jadi selama job yang menahan `disablesleep` 1 dari R111, bukan `caffeinate`
  saja. Yang terukur untuk `caffeinate`: di baterai tanpa job, dengan penahan `-s` jalan dan `disablesleep` 0 →
  tidur (temuan 21). Dicolok → tidak terukur terpisah (lid ditutup 08:14:39, `disablesleep` terbaca 1 pada
  08:15:25). Belum: ketiga keadaan dengan setelan mati dan tanpa aturan R91, jadi efek `caffeinate -i` saja saat
  lid ditutup tetap belum terukur.
- T-44 SEBAGIAN. (a) 5 MB: percobaan pertama putus di tengah kirim (`sync-failed`, job jalan di host, 57 dtk,
  folder kerja bersih); diulang → jalan di worker, 32 dtk: LULUS. (b) 49 MB: dihentikan batas 120 dtk, `pick`
  `vpn-slow`, pesan `vpn-slow` tercetak sesudah satu baris galat rsync, job jalan di host, total 143 dtk, folder
  kerja worker kosong: LULUS menurut
  harapan K32 (Q62). (c), (d), dan (e) tidak dijalankan. Pada percobaan pertama (a) dua baris tercetak untuk
  `sync-failed` (temuan 6).
- T-45, T-46, dan T-47: tidak ada di catatan uji itu.
- TERBUKA T-48 (K33; maintainer dan pemilik; worker berversi 1.3.6, di baterai; mengubah daya dan lid = izin
  pemilik per langkah). Selama menunggu penguji tidak memanggil ssh ke worker, hanya `tailscale ping` di akhir
  (temuan 21). (a) job 5 menit, lid ditutup selagi job → job selesai dan hasil kembali; dua siklus sesudahnya
  worker tidak menjawab; sesudah lid dibuka, log `pmset` memuat baris masuk tidur sesudah jam job selesai dan
  `awake.json` ber-`reason` `on-battery`. (b) sama dengan lid terbuka → worker tetap bangun. (c) untuk PRD Q67:
  dicolok, lid ditutup, tunggu `reason` `on`, charger dicabut tanpa membuka lid, 5 menit → dicatat tidur atau
  tidak. Dicatat juga pesan Telegram yang terkirim sesudah (a) (batasan §18.6).
  K34 (PRD Q67 dijawab): butir (c) sekarang punya harapan, tidur. Sesudah charger dicabut, dalam dua siklus
  worker tidak menjawab; sesudah lid dibuka, log `pmset` memuat baris masuk tidur sesudah jam charger dicabut
  dan `awake.json` ber-`reason` `on-battery`. Dicatat juga sebab yang tertulis di baris log itu. Sebab pelepasan
  lain (baterai rendah, host tidak terdengar, saklar dimatikan, app worker ditutup) tidak punya butir uji nyata.

### 18.5 Keamanan
1. Tidak ada sudo, tujuan jaringan, token, atau izin baru. `rsync --dry-run` jalan lokal.
2. `state/cleanup/`: baris dijalankan sebagai `rm -rf` di worker hanya kalau berbentuk `.sidekick/work/<nama>`
   dengan huruf, angka, titik, garis bawah, dan tanda hubung. Nama itu dibuat host dari nama folder yang sudah
   disaring dan hash; tidak ada bagiannya yang datang dari worker. K32 (Q61): yang dijalankan atas baris itu
   pembersihan U98 (isi folder kecuali nama di `syncExclude`), bukan `rm -rf` atas foldernya; syarat bentuk
   barisnya tetap.
3. Berkas PID ada di worker dan bisa diubah akun worker itu. Akibat terburuk: host menghentikan proses lain milik
   akun yang sama, yang memang bisa dihentikan pemilik akun itu. Tidak ada hak baru.
4. Perbaikan R116 dan R117 hanya dicetak; tidak ada yang dijalankan. `find-vpn` sendiri tidak berubah (alamat
   yang ditulis ke `~/.ssh/config` tetap disaring, dengan cadangan).
5. K31 memperpendek waktu `disablesleep` 1: worker di baterai tanpa job tidak lagi terjaga di tas (risiko panas
   yang dicatat T-25).
6. K33 (U109): `pmset sleepnow` jalan tanpa sudo, jadi tidak ada hak baru; proses mana pun milik akun worker
   sudah bisa memanggilnya. Aturan R91 tetap dua argv. `ioreg` hanya membaca. Akibat terburuk mengubah
   `awake.json` dengan tangan: worker tidur sekali, di baterai dengan lid tertutup.
   K34: syarat U109 tidak lagi membaca `awake.json`. Yang bisa memicunya dari akun worker: menulis `switch.json`
   atau `running.json` supaya `awake` melepas. Akibat terburuknya sama, worker tidur sekali di baterai dengan
   lid tertutup, dan akun itu sudah bisa memanggil `pmset sleepnow` langsung. Tidak ada hak baru (bacaan kode).

### 18.6 Batasan v1.3.5
- Jeda satu siklus app worker (bawaan 30 dtk) antara job tiba dan `disablesleep` 1, dan antara job selesai dan 0.
  Lid yang ditutup dalam jeda pertama memutus job. K33: sesudah job terakhir selesai dengan lid tertutup di
  baterai, worker masih bangun paling lama satu siklus itu, lalu ditidurkan (U109). Deretan job berurutan dengan
  jeda yang tertangkap satu siklus ikut terpotong: job berikutnya menemukan worker tidur dan jatuh ke worker lain
  atau host.
- Worker yang tertidur di baterai tidak dibangunkan oleh job; ia tak terjangkau sampai lid dibuka atau dicolok
  (PRD Q59). K32 (Q59): keterangan kemungkinan tidur hanya muncul kalau host sempat membaca kesehatan worker
  sesudah charger dicabut (tiap 5 menit). Charger dicabut lalu lid langsung ditutup → pesan 1.3.4 tanpa
  keterangan. Sebaliknya, keterangan itu bisa tampil untuk worker yang sebenarnya putus karena sebab lain.
- Alasan di kartu berumur sampai 5 menit, seperti field kesehatan lain.
- Host 1.3.4 dengan worker 1.3.5: `reason` `job` terbaca sebagai tidur dimatikan di luar Sidekick, dan worker di
  baterai tanpa job tampil dengan teks lama setelan mati atau app ditutup (kartu 1.3.4 tidak membaca alasan). Host
  diperbarui dulu.
- Host 1.3.5 dengan worker 1.3.4: worker itu masih menahan di baterai dan melapor `on`, jadi kartu host menulis
  dicolok. Hilang begitu worker diselaraskan (R99).
- Ambang ukuran bukan batas waktu: pada laju terukur 04-12 kiriman 49 MB butuh lebih dari 8 menit (PRD Q62).
  Hasil yang ditarik kembali tidak dibatasi. K32 (Q62) menambah batas waktu 120 dtk untuk kiriman. Pada
  sambungan seperti 04-12 batas itulah yang menentukan, bukan 50 MB: kiriman 10 MB pun pindah ke host, sesudah
  menunggu 120 dtk. Tiap run membayar tunggu itu lagi; hasil run sebelumnya tidak diingat. Dengan bawaan aman PRD
  Q66 batas itu tidak bisa dimatikan, jadi `run.vpnMaxMB` 0 tidak lagi sama dengan perilaku 1.3.4.
- K32 (Q63): share yang putus di worker berjalur `vpn` tidak lagi diberitakan lewat Telegram atau Ringkasan; yang
  tersisa baris peringatan di `doctor` dan teks di baris SSD bersama.
- K32 (Q64): job bisa menunggu slot worker `cable` atau `lan` yang penuh (R85) padahal host kosong; itu aturan
  antre yang sudah ada, sekarang juga tercapai dari jalur ini.
- Pengukuran menambah waktu mulai job di jalur `vpn`; untuk pohon berkas besar lamanya tidak diukur.
- Sebab kegagalan sesaat belum terbukti (temuan 11). Percobaan ulang menambah paling lama 8 dtk saat worker yang
  baru saja menyala benar-benar mati.
- Efek `caffeinate` saat lid ditutup belum terukur (T-43); sampai itu teks kartu untuk `worker.keepAwake` di
  baterai berstatus dugaan. K33 (uji 05-12) mengganti kalimat ini: `caffeinate -s` terukur tidak menahan tidur
  lid di baterai (temuan 21), jadi teks kartu Tidur bila lid ditutup untuk `worker.keepAwake` di baterai tanpa
  job bukan dugaan lagi. Tetap belum terukur: `caffeinate -i` saja (hanya `worker.keepAwake`, tanpa aturan R91)
  saat lid ditutup selagi ada job di baterai, dan `caffeinate -s` saat dicolok dengan lid tertutup. Teks kartu
  untuk yang pertama tetap berstatus dugaan.
- Penghentian proses di worker menjangkau proses job dan anak langsungnya saja.
- K33: U109 hanya menutup perpindahan `job` → `on-battery`. Perpindahan lain dari 1 ke 0 dengan lid tertutup
  tidak ditidurkan: charger dicabut tanpa membuka lid (`on` → `on-battery`), pelepasan baterai rendah (`battery`),
  saklar dimatikan, host diam 10 menit, dan app worker ditutup. Untuk yang pertama ada satu pengamatan yang cocok
  tetapi tidak terpisah dari ssh penguji (temuan 22). PRD Q67.
  K34 mengganti butir ini: kelimanya sekarang ditidurkan (U109). Yang tetap tidak ditidurkan: pelepasan saat
  tersambung listrik dengan lid tertutup (saklar dimatikan, host diam, app ditutup), dan pelepasan saat sumber
  daya tidak terbaca.
- K34: job yang masih jalan di worker terputus saat worker ditidurkan karena baterai rendah, host tidak terdengar
  10 menit (U77: host mati, `watch` dan app host tidak jalan, atau worker keluar jangkauan), saklar dimatikan,
  atau app worker ditutup.
  §15.6 sudah menulis begitu untuk saklar dan pengaman baterai. Kalau sebab temuan 19 benar, worker 1.3.5 dalam
  keadaan itu tetap bangun dan jobnya jalan terus; perbedaan itu tidak diuji.
- K34: nilai `disablesleep` 1 yang dipasang di luar Sidekick tidak dibedakan. Dengan setelan otomatis dan aturan
  terpasang `awake` melepasnya di baterai tanpa job (sejak K31), dan sekarang juga menidurkan worker kalau lid
  tertutup (dicoba dengan tiruan, §18.4).
- K34: pelepasan baterai rendah sekarang diikuti worker tak terjangkau, jadi kejadian itu bisa menghasilkan dua
  pesan: pesan baterai (U79), lalu pesan tak terjangkau (R25). Bacaan kode, tidak dijalankan.
- K33: worker yang ditidurkan U109 menjadi tak terjangkau, jadi host mengirim satu pesan (R25) tiap job terakhir
  yang selesai di baterai dengan lid tertutup. Keterangan kemungkinan tidur (U107) memakai `sleepReason` dari
  pembacaan kesehatan terakhir (tiap 5 menit); kalau pembacaan itu jatuh selagi job jalan isinya `job`, dan pesan
  serta kartu tanpa keterangan itu (bacaan kode, tidak dijalankan).
  K34: pesan itu sekarang juga menyusul charger yang dicabut, pelepasan baterai rendah, dan app worker yang
  ditutup, selama lid tertutup di baterai. Host tidak terdengar tidak menambah pesan: worker itu sudah tak
  terjangkau, atau host tidak jalan. Saklar yang dimatikan juga tidak: worker berstatus mati dengan sebab manual
  tidak diberitakan. Bacaan kode.
- K33: `reason` sebelumnya dibaca `awake` dengan `jq`. Worker tanpa `/usr/bin/jq` (macOS 14) tidak pernah
  ditidurkan U109 (bacaan kode).
  K34 mengganti butir ini: syarat U109 tidak lagi memakai `jq`, jadi worker tanpa `/usr/bin/jq` ikut ditidurkan.
  Yang tersisa di worker itu: pengaman baterai tidak pernah melepas, karena pelepasan siklus kedua membaca
  `reason` sebelumnya dengan `jq`; nilai tetap 1 di bawah 20%. Baris pembacanya ada sejak build 02-12, jadi ini
  bukan akibat K34. Dicoba dengan `jq` tiruan yang gagal (§18.4), tidak di macOS 14.
- K33: dasar U109 satu pengamatan di satu MacBook, dan `pmset sleepnow` dicoba sekali lewat ssh, bukan dari app
  worker. Jalur utuhnya (app worker → `awake` → tidur) baru lulus dengan tiruan (AC94); uji nyata T-48 belum. Lid
  tertutup dengan layar luar di baterai tidak diuji.
  K34: perluasan ke sebab lain tidak punya pengamatan sendiri di mesin nyata. Untuk charger dicabut ada satu
  pengamatan yang tidak terpisah dari ssh penguji (temuan 22); untuk baterai rendah, host tidak terdengar, saklar
  dimatikan, dan app ditutup tidak ada. Yang ada cek tiruan: tiga di repo (AC94), sisanya di luar repo (§18.4).
  Lid tertutup dengan layar luar: syarat U109 hanya membaca keadaan lid, bukan layar. Kalau `ioreg` menjawab lid
  tertutup di sana (tidak diperiksa penyusun; mesin penyusun tanpa lid), worker yang sedang dipakai begitu ikut
  ditidurkan pada tiap pelepasan di baterai, misalnya saat charger dicabut. Tidak diuji.
- K33, campuran versi: worker 1.3.5 tetap berperilaku temuan 19 sampai diselaraskan (R99). Host 1.3.5 dengan
  worker 1.3.6 tidak melihat perbedaan, karena tidak ada nilai baru.

## 19. v1.4: mesin di papan, papan di worker, kerja berat dibagi (U110–U124)
PRD K35 (07-12) menyetujui lingkup lima butir (A, B, C1, C2, C3); K36 menjawab Q68–Q73. Di luar keputusan itu,
bagian ini rancangan penyusun, belum ditinjau pemilik, belum ada kode. Rujukan baris pada baseline `55525a4`.

### 19.1 Arsitektur
```
Host                                                    Worker
watch, tiap siklus (kerja + tidur pollSeconds, bawaan 30 dtk)
 ├ status --json ──────────────┐
 ├ ps → state/heavy/ (C3)      ├→ board.json: machines[], machinesAt
 └ board_json                  ┘        │
                                        ├→ app host (S8), web (S9)
                                        └→ state/board-worker.json (tersaring)
ssh status yang sudah ada (wjson) ──── board-worker.json ───▶ ~/.sidekick/board.json → app worker (S8, hanya-baca)
~/.sidekick/shims/<nama> / .on (C2) → sidekick run --auto → jalur run + antrean yang ada
```
Tidak ada proses, port, kunci ssh, atau arah sambungan baru. Penulis `board.json` tetap satu, yaitu `watch`.
Antrean job otomatis memakai antrean `run` yang sudah ada (`state/queue/`, `queue.waitMinutes`, keluar 4), bukan
jalur baru ke host: itu isi K36 untuk Q72.

### 19.2 Temuan penyusun (07-12; baca kode, bacaan baca-saja atas state host, dan spike lokal di folder sementara)
1. `board_json` (`:1276`) menerima `status --json` dan hanya meneruskan nama, jenis, `switch`, `reason`, `path`,
   `busy`, `running`, `maxJobs`, `waiting`, dan `up` per worker (`:1303`–`:1306`); untuk host hanya judul dan
   jenis. Beban, CPU, dan RAM ada di masukan itu (`metrics_json`, `:679`) dan dibuang.
2. `board.json` ditulis paling sering tiap 60 dtk (`:2483`), sedangkan `status` dibaca tiap siklus (`:2470`).
   Worker yang baru menyala bisa baru tampil sesudah 60 dtk ditambah satu siklus.
3. Web: bagian Mesin sudah ada (`cli/web/index.html:661`–`683`) dan halaman dibaca ulang tiap 30 dtk
   (`cli/web/index.html:967`). App: kolom
   Sedang kerja hanya menulis mesin yang punya kartu (`app/Sources/Board.swift:305`–`307`), dan struct `Board.W`
   hanya membaca `name`, `title`, `kind`, `up` (`app/Sources/Board.swift:18`).
4. App worker menyaring halaman Papan, Alat, dan Worker (`app/Sources/Window.swift:18`); `board` di peran worker
   diizinkan CLI (`:2893`) tetapi hanya membaca harness di mesin itu.
5. Host sudah menulis dua berkas ke worker tiap siklus status dalam satu ssh: `switch.json` dan `running.json`
   (`:705`, `sput`, `wput`). Worker tidak punya kunci ke shell host: kunci tunnel dibatasi satu port tanpa shell
   (§3). Share hanya memuat `dataRoot`, dan di jalur `vpn` bisa tidak ter-mount (§18).
6. Ukuran terukur 07-12: `board.json` host 16,6 kB dengan 43 kartu; tanpa `ask`, `actions`, `chat`, `open`,
   `quota`, dan `usage` 12,4 kB. Batas argumen macOS 1 048 576 byte.
7. `run` membangun perintah worker dari `REMOTE_ENV` (`:15`) dan argv (`:535`); lingkungan pemanggil tidak ikut.
8. Spike shim: tautan simbolik putus di PATH dilewati `bash`, `zsh`, `sh`, `env`, `python3`, dan `node`, lalu
   program berikutnya di PATH yang jalan. `bash` yang sudah pernah memanggil shim lalu shim itu dihapus gagal
   dengan No such file sampai `hash -r` atau shell baru; `zsh` pulih sendiri. Shim `sh` yang meneruskan ke program
   asli menambah ±18 ms per panggilan (22,0 ms dibanding 4,2 ms, rata-rata 20 panggilan).
9. `ps -Ao pgid=,%cpu=,comm=` di host selesai dalam 0,02 dtk. `%cpu` adalah rata-rata meluruh sampai satu menit
   (halaman manual), jadi satu bacaan sudah berarti kira-kira semenit terakhir. Dua kelompok teratas saat itu:
   peramban tanpa kepala 52%, WindowServer 42% (bukan milik akun).
10. `status --json` 07-12 17:06: host beban 3,88 dan CPU 27% pada 10 inti; worker beban 3,26, CPU 10%, 0 dari 2
    slot. Pada saat yang sama tidak ada job Sidekick berjalan di mana pun.
11. `host_busy` (`:957`) sudah membedakan job Sidekick di host dari beban lain; `cmd_stats` (`:2149`) menghitung
    hanya job di worker.
12. Tes yang ada punya fungsi `ps` (`cli/tests/cli.sh:1073`) yang menyembunyikan baris `caffeinate` dan menambah
    isi `~/.ps` tiruan. Ia tidak menjawab kolom `pgid` dan `%cpu`.
13. App Papan menunggu 60 dtk SESUDAH pembacaan (`app/Sources/Board.swift:157`); web memakai interval 30 dtk
    (`cli/web/index.html:967`). `watch` tidur `pollSeconds` (bawaan 30 dtk) SESUDAH seluruh `watch_once`
    (`cli/sidekick:2583`–`2585`), bukan mulai tiap 30 dtk. `board_json` menunggu adaptor paralel sampai 5 dtk
    (`:1277`–`:1289`); status, penyalinan web, parity, dan langkah lain juga memakan waktu. Jadi batas 120/210
    dtk Run 2b belum terbukti; U112 memakai anggaran bersyarat dan T-49/T-50 mengukur jalur lengkap.
14. Shim pembungkus `sh` menambah ±18 ms (temuan 8), dan `run` membangun perintah worker dari `REMOTE_ENV`
    (`:15`) sehingga environment pemanggil tidak ikut; itu yang membuat klaim U120 bisa diuji, bukan hanya
    dijanjikan.

### 19.3 Rancangan (usulan penyusun)
- U110, U111 Blok Mesin. `board_json` menambah `machines[]`: host di indeks 0, lalu worker menurut config. Isi per
  mesin dirakit `jq` dari masukan `status --json` yang sudah ada (temuan 1), ditambah `jobs` dari `jobs[]` status
  yang `machine`-nya sama: `id`, `label`, `cmd` (120 huruf pertama), `since` dari `startedAt`, `kind`, dan `auto`
  opsional. `claim` tetap `kind:external`; `heavy[]` membawa `name`,`cpuPct`,`since`,`pgid` seperti BSD §12.2.
  `workers[]` lama tetap ditulis apa adanya untuk halaman dan app 1.3.x. Tanpa ssh tambahan. Alasan menaruhnya di
  `board.json`: app, web, dan salinan worker membaca satu berkas, dan logika tetap di CLI (§1).
- U112 Kesegaran. `status --json` dibaca tiap siklus. `board.json` ditulis ulang saat ringkasan mesin (nama,
  `up`, `switch`, `running`, `waiting`, identitas job, `heavy`) berubah, atau 60 dtk lewat; perubahan angka saja
  boleh menunggu tulis berkala itu. `machinesAt` = `ts` status yang benar-benar ditulis, bukan jam refresh UI.
  Anggaran worker baru menyala: host ≤ C + S + B + 60 + L; worker ≤ 2(C + S) + B + max(60, Cw + 30) + L.
  C/Cw = maksimum selang mulai-ke-mulai siklus host/worker sehat terukur (kerja + tidur), S = maksimum durasi
  status termasuk reach/ssh, B = snapshot status sampai board terbit (usage, adaptor paralel, serialisasi,
  salinan web), L = maksimum waktu baca/render UI terukur. Gunakan nilai maksimum dari rangkaian uji, bukan rerata.
  App memakai jendela 60 dtk, web 30 dtk; web worker juga menunggu publikasi lokal Cw. T-49/T-50 mencatat semua
  komponen dan ujung-ke-ujung; batas 60/120/210 dtk tidak dijanjikan tanpa pengukuran. Jalur gagal/timeout tidak
  punya batas kesegaran: tampilkan umur `machinesAt` >3 menit. Ini perubahan AC karena durasi siklus tak dibatasi.
- U113 Papan ke worker. Sesudah `board.json` ditulis, `watch` menulis `state/board-worker.json`: `board.json`
  tanpa `quota`, `usage`, dan tanpa `ask`, `actions`, `chat`, `open` di tiap kartu, ditambah `readOnly` true.
  `wjson` (`:705`) menambahkan satu perintah tulis ke ssh status yang sama (pola `wput`: berkas sementara lalu
  ganti nama) kalau berkas itu lebih baru dari kiriman terakhir ke worker tersebut (`state/board-sent/<worker>`).
  Tujuan: `~/.sidekick/board.json`. Dimatikan dengan `board.toWorkers` false.
  Batas keras: min(262144 byte, ARG_MAX lokal/4), diukur dalam BYTE setelah escaping; seluruh argv + lingkungan
  ssh juga harus muat ARG_MAX. Simpan paling banyak 512 kartu menurut prioritas/urutan papan (bukan menghapus
  pertanyaan tertua lebih dulu); potong dari ujung sampai muat dan set `truncated:true`. Mesin/antrean tetap utuh.
  Bila bagian wajib saja melewati batas, jangan kirim; `wlog` mencatat dan salinan lama menua. Papan host tidak
  dipotong. Angka 12,4 kB adalah bacaan Run 1, bukan batas teruji untuk semua papan.
  `ConnectTimeout`/`ServerAlive*` hanya membatasi sambungan/peer tak menjawab, BUKAN proses remote yang hang
  sementara ssh masih menjawab. Tambahkan `cap 20` pada satu ssh status yang sama; timeout kiriman dicatat,
  pengakuan sukses wajib sebelum penanda `board-sent` diperbarui; tanpa pengakuan dicoba siklus berikut.
  Tulis berkas sementara unik dengan `umask 077`, pastikan mode 600 dan direktori `~/.sidekick` 700, lalu rename.
  Web worker memakai salinan yang sama, baik mode statis maupun login; `/action` tetap ditolak, tanpa fallback
  ke papan lokal atau data host lain. `watch` worker hanya menyajikan cache, tidak menjalankan jalur host.
  `board.toWorkers:false`: host menghapus cache kiriman + penanda sukses dan mengirim `rm -f` cache worker lewat
  ssh yang sama, juga saat saklar off tetapi worker masih terjangkau. Perintah shell ini bekerja di worker
  1.3.x maupun 1.4; worker offline baru dicabut saat kontak berikut. Web worker 1.4 ikut menghapus salinan publik
  dan data UI di memori. Host 1.3.x/downgrade tidak mengirim pencabutan: cache lama tetap tampil dengan umurnya
  sampai dibersihkan tangan; versi host tak boleh ditebak dari ada/tidaknya berkas.
- U114 Hanya-baca. App worker membaca `~/.sidekick/board.json` dengan dekoder `Board` yang sama. `actions` tidak
  ada di berkas, jadi tombol tidak digambar; `open` tidak ada, jadi kartu tidak bisa dibuka. `board_act` sudah
  menolak peran worker (`:1350`). App/web worker tidak memanggil `board --json` atau mengambil usage/kuota lokal
  untuk halaman ini; penolakan aksi juga ditegakkan server, bukan hanya menyembunyikan tombol.
- U115 Mode gagal. Umur dihitung dari `ts` berkas. Lebih dari 3 menit (ambang yang sama dengan web,
  `cli/web/index.html:654`): isi
  tetap tampil dengan jam datanya. Berkas tidak ada: keadaan kosong (AFD §26). Berkas rusak: sama dengan tidak
  ada. Host mati tidak menghapus berkas itu.
- U116 Kontrak tim. Isinya di PRD U116; tempatnya skill tim di luar repo (IPD T95) dan satu bagian di
  `INSTALL-AGENT.md` untuk pengguna lain.
- U117 Kepatuhan. `cmd_stats` menambah objek `week` (jendela 7×24 jam mundur dari saat perintah; `since` dan
  `until` ditulis supaya jendelanya bisa diperiksa ulang): detik job `run` dan `claim` dari `jobs.jsonl` di semua
  mesin, detik kerja berat host dari `state/heavy.jsonl` (U122), dan `sharePct` = 100 × bagian pertama / jumlah
  keduanya. Gabungkan event start/end menurut `id` (bukan menjumlah baris); jenis `claim` tersimpan sebagai
  `kind:external` di baseline. `jobs` menghitung ID yang intervalnya beririsan jendela; `autoJobs` subset-nya.
  - Jendela [since, until) = [saat perintah − 604800 detik, saat perintah), hitung epoch agar lintas zona/DST
    tidak mengubah durasi. Pangkas SETIAP interval ke jendela; job yang melintasi batas tidak dihitung penuh.
  - Mulai dari event start `ts` atau `state/running.startedAt`; selesai dari start + `durationMs/1000`, atau
    end `ts` bila durasi null. Job tanpa end hanya dihitung sampai `until` bila ID/PID masih hidup di
    `state/running/` (`runningJobs`); rekaman tak lengkap/tak valid masuk `skipped`, bukan dianggap hidup abadi.
  - `heavy.jsonl` DAN kelompok aktif `state/heavy/` yang sudah memenuhi ambang ikut dihitung; [since, until)
    berakhir pada sampel terakhir di atas ambang, bukan dua siklus tenggang penghapusan. Gabungkan interval
    beririsan untuk identitas kelompok yang sama. `seconds` durasi kelompok, tidak dikalikan persen CPU.
  - `process-seconds` di kontrak ini berarti jumlah job/group-seconds, bukan CPU-seconds atau jumlah proses
    turunan: dua job paralel 10 menit = 20 menit. Keluaran teks menyebut batas itu dan bukan wall-clock.
  - Buang HANYA irisan interval kelompok `heavy` yang identitas PID/PGID-nya terbukti milik job host (U122),
    simpan detiknya di `heavyOverlapSeconds`; kerja host lain yang kebetulan bersamaan TETAP dihitung.
    Identitas yang tak cukup tidak ditebak dari jam saja: rekam di `skipped` dan sebut keterbatasannya.
  - Penyebut nol (belum ada job dan belum ada kerja berat) → `sharePct` null, bukan 0 atau 100. `sharePct` juga
    bukan ukuran kepatuhan lengkap: ia hanya membandingkan dua sumber yang bisa diukur Sidekick, dan tidak
    melihat proses host yang tidak melewati ambang C3 atau yang berumur di bawah dua siklus. Kalimat itu ikut di
    keluaran teks `stats` mingguan, bukan hanya di dokumen.
  - Bagian `stats` lama (semua waktu, per mesin) tidak berubah; `week` tambahan.
  Batasan yang tetap: job `claim` dihitung sebagai lewat Sidekick walau jalan di host; proses pendek atau CPU
  rendah di host tidak terlihat.
- U118 Kirim otomatis. Keadaan nyala punya satu sumber: berkas penanda `~/.sidekick/shims/.on` (kosong). Shim
  sendiri tidak pernah membaca config; pola dan jalur program sudah ditanam saat `auto on`.
  `sidekick auto on` (host):
  1. Validasi `auto.patterns` dan tambahan per proyek `auto.projects` dengan aturan BSD §12.1; pola rusak →
     keluar 2, tidak menulis apa pun. Shim memuat pemetaan direktori fisik → pola saat `auto on`; tambahan tes
     di proyek A tidak mengaktifkannya di proyek B. Nama program literal, wildcard hanya pada argumen akhir kata.
  2. Untuk tiap nama program di pola, cari program aslinya SEKALI: jalankan pencarian PATH setelah semua entri
     yang secara fisik menunjuk direktori shim dibuang, ubah hasil `command -v` menjadi jalur mutlak berkas,
     dan tolak builtin/fungsi serta symlink yang kembali ke shim (mencegah rekursi). Program tidak ditemukan atau bukan berkas yang bisa dieksekusi →
     peringatan satu baris, nama itu dilewati, sisanya tetap ditulis; `auto status` melaporkannya sebagai
     `missing`.
  3. Tulis tiap shim dengan shell murni (tanpa `eval`, tanpa membaca config): variabel tetap, `case` untuk
     pencocokan pola, `exec` ke jalur mutlak `sidekick` atau jalur mutlak program asli. Shim tidak memanggil
     `sh -c` dan tidak menyusun perintah dari argumen.
  4. Serialkan `auto on/off` dengan kunci direktori; operasi kedua keluar 1, tidak mengubah keadaan. Siapkan
     dan validasi SEMUA shim di direktori 700, berkas 755, sebelum menyentuh generasi aktif. Cabut `.on` lama
     sebelum mengganti satu pun shim, simpan salinan lama, lalu rename per berkas; selama ini shim hanya
     meneruskan program asli. Publikasikan penanda kosong lewat `mv` atomik PALING AKHIR. Gagal publikasi:
     pulihkan shim lama dari salinan, biarkan `.on` tidak ada, keluar 1 dan laporkan C2 mati; jangan mengklaim
     folder lama utuh setelah penggantian sebagian. Mati mendadak tetap meninggalkan C2 off; `auto on` ulang
     memulihkan. Shim lama untuk pola yang dihapus dipertahankan sebagai penerus program, agar cache shell aman.
  5. Cetak satu baris berisi folder shim dan baris PATH yang perlu ditambahkan.
  `sidekick auto off` menghapus penanda dengan `rm -f` (atomik di level berkas: pembaca berikutnya melihat ada
  atau tidak ada, tidak pernah setengah). Shim tetap di tempat dan sejak itu hanya meneruskan ke program asli;
  ia tidak memanggil `sidekick` sama sekali. Penghapusan folder shim tetap dengan tangan (temuan 8).
  Shim yang sudah ada tetapi rusak (jalur program hilang, isi lama) diperbaiki oleh `auto on` berikutnya; tidak
  ada pemulihan otomatis di latar.
  Deteksi interaktif: lewati bila salah satu fd 0/1/2 adalah terminal atau proses punya controlling tty dari
  `ps -o tty= -p $$`; argv interaktif yang dikenal (`ffmpeg` dengan input `-`/`pipe:0`, `blender -i`) juga dilewati.
  Ini bukan bukti sempurna: pola render/ffmpeg/blender pun bisa membaca stdin, menanyakan overwrite, atau memakai
  `/dev/tty`. `SIDEKICK_AUTO=0` dan `.sidekick-local` tetap jalan keluar; batas ini disebut di catatan rilis.
  Alasan memilih shim: perintah tanpa awalan hanya bisa dicegat di PATH; fungsi shell tidak sampai ke proses yang
  dijalankan agen tanpa shell interaktif.
- U119 Pengecualian. Di shim, berurutan, semuanya berakhir di program asli: `SIDEKICK_AUTO=0`; `SIDEKICK_JOB`
  terisi (di dalam job Sidekick; `run` memasangnya di host dan worker, mencegah putaran); penanda tidak ada;
  kondisi interaktif U118; argv di luar pola. Di `run --auto`: folder kerja di luar `dataRoot` atau memuat
  `.sidekick-local` → program ASLI dari jalur mutlak tertanam dijalankan di tempat dengan `SIDEKICK_AUTO=0`,
  tanpa baris `jobs.jsonl`; bukan `exec` nama yang kembali ke shim. Kode 3 boleh berasal dari program itu,
  tidak dari penolakan `dataRoot`. Argumen untuk worker tetap nama program, bukan jalur host yang belum tentu ada.
  Semua slot worker terisi → tiket antrean `run` yang ada dipakai; saat habis `queue.waitMinutes`, `run --auto`
  keluar 4 dan event end `status:expired` melalui `qexpired` (`cli/sidekick:279`–`282`), dengan tambahan pesan
  C2 `sidekick: queue expired`, TANPA event start. Program sendiri bisa keluar 3/4: lihat stderr dan event per ID;
  ketiadaan event start juga dapat berarti jalur lokal yang memang tidak dicatat, bukan pembeda tunggal.
  `queue.waitMinutes` 0 berarti antrean dimatikan: `run --auto` langsung keluar 4
  (`sidekick: queue disabled`), TIDAK pindah ke host — berbeda dari `run` yang diketik, yang menurut R86 memakai
  host saat antrean 0. Semua worker mati atau dimatikan: aturan `run` yang ada, jalan di host dengan `fallback`
  true. Untuk C2, kegagalan kirim `sync-failed`/`vpn-slow` atau batas `vpn-large` dengan worker masih hidup
  menghasilkan exit 1 + stderr sebabnya, tanpa event start dan tanpa menjalankan program di host. Pengecualian
  lokal U119 tetap lokal; `run` manual tidak diubah. Ini menjaga host otomatis hanya saat semua worker mati/off.
  Selama menunggu, program belum dijalankan dan hasilnya tidak dikirim ke worker mana pun.
- U120 Lingkungan. Tidak ada perubahan pada cara `run` membangun perintah worker (temuan 7); tes menguncinya
  (AC103). Baris mulai `jobs.jsonl` menambah `auto`.
- U121 Mematikan. `sidekick auto off` menghapus penanda. Shim tetap di tempat dan sejak itu hanya meneruskan ke
  program asli, tanpa memanggil `sidekick`; menghapus shim akan menggagalkan `bash` yang sedang jalan (temuan 8).
  Folder shim dihapus dengan tangan sesudah dibuang dari PATH. Sementara: `SIDEKICK_AUTO=0`. Per proyek:
  `.sidekick-local`. `auto status` mencetak keadaan, pola, dan apakah folder shim ada di PATH pemanggil.
- U122 Catat kerja berat. Tiap siklus host: satu `ps -Ao uid=,pid=,ppid=,pgid=,%cpu=,comm=`, filter UID akun,
  jumlahkan CPU per PGID. `%cpu` macOS adalah rata-rata meluruh sampai satu menit (bukan jendela tepat satu menit).
  Baseline `state/running/` menyimpan PID pemanggil `run`/PID `claim`, BUKAN selalu PID program; PGID belum ada
  (`cli/sidekick:522`, `:606`). T98 menambah identitas `pid`/`pgid` opsional job host dan mengaitkan turunannya
  lewat PPID. Jangan membuang seluruh PGID shell yang juga memuat proses tak terkait: keluarkan hanya PID job
  dan turunannya, baru jumlahkan sisanya. `watch` dan nama dasar `heavy.exclude` juga dikecualikan.
  `state/heavy/<pgid>` memuat UID, PID pemimpin, epoch pertama/terakhir di atas ambang, CPU terakhir, dan jumlah
  sampel berturut. Ambang tercapai bila setiap sampel ≥`heavy.cpuPct` selama `heavy.minutes`; dua sampel yang
  berjarak lima menit tidak cukup. Sampel rendah/gagal mereset hitungan; jeda >2×selang siklus teramati memutus
  interval. PGID/PID dipakai ulang → interval baru. Dua siklus rendah/hilang menghapus tanda; interval selesai
  pada sampel tinggi terakhir, ditulis dengan `name`,`since`,`until`,`seconds`,`cpuPct`,`uid`,`pid`,`pgid`.
  Kelompok aktif ikut laporan mingguan (U117). Ini durasi hasil sampling, bukan bukti CPU kontinu; proses yang
  memisah sesi/kelompok bisa lolos. Tidak ada sinyal ke proses pengguna.
- U123 Tanda. Kelompok yang memenuhi sampel berturut U122 masuk `machines[0].heavy[]`: `name` (nama program
  pemimpin, tanpa jalur dan argumen), `cpuPct`, `since`, `pgid`. Tidak ada sinyal ke proses mana pun.
- U124 Setelan. `heavy.cpuPct` (100 = satu inti), `heavy.minutes` (0 = mati, `ps` tidak dipanggil),
  `heavy.exclude[]`. Bawaan: PRD Q69.

### 19.4 Butir uji
Otomatis: AC95 sampai AC106. AC101 dan AC102 diuji dengan pola tambahan eksplisit dan keadaan antrean. Tiruan:
fungsi `ps` yang ada diperluas supaya menjawab kolom `uid`, `pid`, `ppid`, `pgid`,
dan `%cpu` (temuan 12); program asli karangan di PATH tes untuk shim, termasuk satu yang sengaja keluar 3 dan
satu yang keluar 4 supaya tabrakan kode diuji, bukan diasumsikan tidak ada.
Selftest app: blok Mesin, halaman Papan worker, kalimat hanya-baca, umur data.
Uji nyata di Mac mini dan MacBook Air pemilik, dengan tangan, tidak di CI. Memasang build, mengubah PATH agen,
dan menyalakan `auto` = izin pemilik per langkah:
- T-49 (U110–U112). Worker menyala tanpa job: tampil di blok Mesin app host dan web dengan beban, CPU, RAM, dan 0
  dari 2. Saklar worker dimatikan lalu dinyalakan: waktu sampai tampil menyala lagi di app dan di web dicatat;
  catat C, S, B, L dan waktu ujung-ke-ujung, lulus bila dalam anggaran U112 (bukan klaim tetap 120 dtk).
  Satu `run` berlabel 2 menit: label tampil di baris worker. Angka >3 menit menulis jam datanya.
- T-50 (U113–U115). App DAN web worker 1.4 dibandingkan dengan snapshot host yang `ts`-nya sama (juga kartu,
  mesin, antrean); ukur C/Cw/S/B/L dan jalur lengkap menurut U112. Tanpa aksi, saklar, isi pertanyaan/kuota/usage.
  Hentikan `watch` host 5 menit dengan izin: data lama tetap tampil berumur. Ulang di `vpn`, web statis/login.
  Matikan `board.toWorkers`: pada kontak ssh berikut cache hilang di worker 1.3.x/1.4 yang terjangkau, salinan
  web dan UI 1.4 kosong pada refresh berikut; worker offline dicabut saat kembali. Uji host downgrade dengan
  cache lama: tampil berumur, bukan otomatis kosong. Kartu >512/teks multibyte → truncation terukur.
- T-51 (U113). Tiga kali sebelum/sesudah kiriman di `cable`/`vpn`: tambahan <1 dtk per worker pada jalur sehat.
  Ukur BYTE setelah escaping dan total argv+env; tiruan remote hang tetapi ssh menjawab harus berhenti ≤20 dtk
  + toleransi penghentian 2 dtk, kiriman gagal tidak mengubah penanda sukses, dicoba ulang tanpa ssh kedua.
- T-52 (U118–U121). `auto.projects` untuk proyek uji ditambah eksplisit `npm test` (bawaan K36 tidak memuatnya);
  sesudah `auto on`, di satu folder proyek dalam `dataRoot`, dari shell bukan terminal dengan folder shim di PATH:
  `npx hyperframes render` atau `ffmpeg` pendek jalan di worker tanpa awalan dan hasilnya kembali; `npm test`
  lewat pola tambahan itu juga jalan di worker. Pola bawaan diuji terpisah: `npm test` dan `npm run build` jalan
  di tempat sebelum tambahan proyek diaktifkan; proyek kedua tanpa opt-in tetap lokal. Perintah yang sama di luar `dataRoot`, dengan
  `SIDEKICK_AUTO=0`, dengan `.sidekick-local`, dan dengan saklar worker mati jalan di host. Semua slot terisi:
  perintah antre dan mulai sesudah slot bebas; `queue.waitMinutes` 0 → keluar 4, program tidak dijalankan.
  `auto off`, shell baru: perintah jalan di host; `auto on` ulang memulihkan shim yang sengaja dirusak (jalur
  program diganti teks). Tiruan menguji gagal `auto on` saat sudah menyala (C2 harus off), on/off bersamaan,
  jalur symlink ke shim ditolak, shell lama sesudah off, argv berisi spasi/metakarakter tidak dievaluasi,
  fd/controlling tty/interaktif dilewati, dan gagal kirim/VPN tidak jatuh ke host. Kedua Mac memakai uji sama.
- T-53 (U116, U117, U122–U124). Kontrak U116: skill tim terbaca semua bot; masing-masing bot menjalankan satu
  job lewat `sidekick run` dan ID-nya ditemukan di `jobs.jsonl` (bukti T95). Satu proses berat sengaja dijalankan
  di host di luar Sidekick selama 7 menit: tanda
  tampil di blok Mesin host sesudah `heavy.minutes`, hilang paling lama dua siklus sesudah selesai, proses tidak
  terganggu, dan `stats --json` menghitungnya di `week` (dengan `since`/`until`, process-seconds, dan
  `sharePct` null bila penyebut nol diuji di data karangan). Satu `run` di host (worker dimatikan) tidak
  ditandai. Satu kelompok proses milik UID lain diabaikan.
- T-54 (campuran versi). Host 1.4 dengan worker 1.3.6, dan sebaliknya: tidak ada galat di app atau log; worker
  1.3.6 menerima berkas papan tanpa menjalankannya.
- T-55 (U126). Di host sungguhan: `sidekick web url --json` = `ready` dengan alamat `.ts.net` tailnet itu; lembar
  "Buka di HP" menampilkan QR; kamera HP (Tailscale akun sama) membuka papan dari QR. Serve dimatikan sementara
  hanya bila pemilik mengizinkan; tanpa izin, keadaan `off` cukup diuji dengan tiruan (AC107).
- Batas U126: alamat dibaca dari `tailscale serve status --json` (format CLI Tailscale, bukan API stabil). Format
  berubah → keadaan `off` palsu dengan perintah serve; tidak ada kerusakan, hanya QR tidak tampil. Perintah
  `tailscale` dicari di PATH lalu jalur Homebrew dan app Tailscale, karena PATH app tanpa Homebrew.

### 19.5 Keamanan
1. B: tidak ada jalan tulis baru ke host. Worker hanya menerima berkas; aksi papan tetap menolak peran worker.
2. B: salinan worker tidak memuat pertanyaan bot, tautan chat, argv `open`, kuota, dan pemakaian. Yang ikut: judul
   kartu, nama agen, dan potongan perintah job. Proses apa pun milik akun worker bisa membacanya (PRD K36 Q71).
   Berkasnya mode 600 di direktori 700, dan dihapus otomatis saat `board.toWorkers` dimatikan (U113).
3. B: isi berkas dikirim sebagai satu argumen ssh ber-`%q`, pola `wput`; teks kartu tidak pernah dijalankan, dan
   batas ukurannya menjaga argumen tetap di bawah ARG_MAX.
4. C2: lingkungan pemanggil tidak dikirim (U120). Argumen perintah dikirim dan tercatat di `jobs.jsonl` seperti
   `run` yang diketik; peringatan README tentang rahasia di argumen berlaku, dan sekarang juga untuk perintah yang
   tidak diketik dengan awalan.
5. C2: folder shim hanya bisa ditulis akun itu (700). Siapa pun yang bisa menulis ke sana sudah bisa mengganti
   program di `~/.local/bin`. Shim memanggil `sidekick` dan program asli dengan jalur mutlak yang dicari dan
   ditulis saat `auto on`; hasil yang menunjuk shim sendiri ditolak (tanpa rekursi).
6. C2: pola dicocokkan atas argv dengan `case` di shell, tanpa `eval` dan tanpa `sh -c`; pola dari config
   divalidasi `load_conf` sebelum ditulis ke shim. Penanda `.on` satu-satunya sumber keadaan nyala dan dibuat
   paling akhir, jadi tidak ada folder shim setengah jadi yang dianggap nyala.
7. C3: yang dicatat nama program, CPU, jam, dan PGID; argumen tidak dibaca, karena bisa memuat rahasia. Filter
   memakai UID akun, bukan nama; hanya proses milik akun itu. Tidak ada sudo dan tidak ada sinyal ke proses.

### 19.6 Kinerja
- A: nol ssh tambahan. Satu `board_json` tambahan tiap keadaan mesin berubah (adaptor: §11), paling cepat
  satu per siklus. Angka mesin dibaca dari `status --json` yang sudah ada tiap siklus (bawaan 30 dtk).
- B: satu argumen ±12,4 kB menurut Run 1, paling banyak satu kiriman per siklus status bila snapshot berubah,
  bukan paling sering 60 dtk. Batas byte dan `cap 20` di U113; lama sehat `cable`/`vpn` diukur T-51.
- C2: ±18 ms per panggilan program yang punya shim (temuan 8), juga saat tidak dikirim. Shim tidak membaca
  config; hanya perintah yang cocok pola yang membayar mulai `sidekick run`, dan saat semua slot terisi ia
  menunggu di antrean (tanpa biaya proses tambahan selain poll antrean yang sudah ada).
- C3: satu `ps` 0,02 dtk per siklus; dengan `heavy.minutes` 0 tidak dipanggil sama sekali.

### 19.7 Mode gagal
| Keadaan | Akibat |
|---|---|
| `watch` mati | `board.json` menua; app host memanggil `board --json` sendiri (R34) dan mendapat `machines[]` tanpa `heavy`; worker menampilkan data terakhir dengan umurnya |
| Worker tak terjangkau | tetap ada di `machines[]` dengan `up` `down`, angka null; salinan papan dikirim pada kontak berikut |
| Kiriman papan gagal | status worker itu tidak gagal karenanya (pola `wput`); dicoba lagi siklus berikut |
| Papan di worker lebih tua dari 3 menit | app worker menampilkan jam datanya, isi tetap tampil |
| `board.toWorkers` dimatikan | cache lokal dihapus; cache worker 1.3.x/1.4 dicabut pada kontak ssh berikut; worker offline masih menyimpan sampai terjangkau, app/web 1.4 mengosongkan pada refresh berikut |
| `status --json` kosong | `machines[]` kosong; kartu tetap tampil |
| Jalur `sidekick` atau program asli di shim tidak ada | C2 off/pengecualian → program asli tanpa `sidekick`; program asli hilang → 127 `auto: original missing`; panggilan yang seharusnya otomatis tetapi `sidekick` hilang → 127 `auto: sidekick missing`, bukan diam-diam host; `auto on` ulang memulihkan |
| Shim dirusak sebagian | `auto status` melapor `missing`/`stale`; `auto on` berikutnya menulis ulang; sampai itu, perintah bisa gagal terang-terangan, bukan salah kirim |
| Antrean habis (`queue.waitMinutes`) | `run --auto` keluar 4 dengan `sidekick: queue expired`, program tidak dijalankan, tidak ada baris mulai; `queue.waitMinutes` 0 → langsung 4 (`sidekick: queue disabled`), bukan host; kode 4 bisa sama dengan kode program, baris stderr yang membedakan |
| Job otomatis gagal kirim atau worker hilang | gagal kirim/VPN sementara worker hidup → exit 1 tanpa mulai, bukan host (U119); putus di tengah job = `interrupted`, tidak diulang |
| Hasil job otomatis tidak tertarik | `pull-failed` seperti sekarang; perintah keluar dengan kode job, dan pesan letak hasil di stderr |
| `ps` gagal | `heavy` kosong; papan tetap ditulis |

### 19.8 Kompatibilitas dan batasan
- Host 1.4, worker 1.3.x: cache diterima/diabaikan app lama, tetapi tetap bisa dihapus lewat shell host 1.4.
  Worker 1.4, host 1.3.x: kosong hanya bila belum ada cache; cache lama sesudah downgrade tetap tampil dengan
  jam datanya. Hapus cache worker dan salinan web sebelum downgrade untuk mencabut data; host lama tidak melakukannya.
- App dan halaman 1.3.x membaca `board.json` 1.4 tanpa perubahan: field baru opsional, `workers[]` tetap.
- `board.json` 1.4 yang lebih besar dari 512 kartu: `machines[]` tetap dikirim, kartu dipotong dan `truncated`
  true; app 1.3.x mengabaikan field itu.
- `load_conf` 1.3.6 (`:74`) hanya memvalidasi kunci yang ia kenal, jadi kunci tingkat atas `auto` dan `heavy`
  tidak dibaca; app 1.3.6 mempertahankan kunci tingkat atas yang tidak ia kenal saat menyimpan
  (`app/Sources/Model.swift:414`–`415`). Subkunci `board.toWorkers` ikut dipertahankan (`:418`).
- Mundur ke 1.3.6 dengan penanda masih ada: shim memanggil `run --auto`, yang tidak dikenal CLI itu, dan perintah
  yang cocok pola gagal dengan kode 2. Jalan mundur wajib menjalankan `auto off` dulu (IPD); sesudah itu shim
  tidak memanggil `sidekick` sama sekali. Kalau langkah itu terlewat, hapus `~/.sidekick/shims/.on` dengan tangan.
- C2 tidak membagi beban ke host menurut angka, dan tidak menyentuh sesi agen: kartu `working` milik harness di
  host tetap di host. Saat semua slot terisi, job otomatis menunggu antrean dan tidak pindah ke host (K36 Q72).
- Keluaran di luar folder kerja, port lokal, dan layanan di host tidak ikut ke worker (PRD §43.7 butir 3).
- `bash` yang sedang jalan menyimpan jalur shim (temuan 8). Karena itu `auto off` tidak menghapus shim, dan
  folder shim yang dihapus dengan tangan baru aman sesudah shell lama ditutup.
- Shim menambah satu baris stderr milik `run` saat job jatuh ke host (`no worker available`). Pemanggil yang
  membaca stderr perintahnya akan melihat baris itu.
- C3 menjumlah per kelompok setelah atribusi turunan job; kerja yang tersebar di banyak kelompok kecil tidak ditandai, dan
  program latar yang memang selalu sibuk perlu masuk `heavy.exclude`.
- Angka `%cpu` di blok Mesin worker berumur satu siklus status; job berdurasi di bawah satu siklus bisa tidak
  pernah terlihat.

### 19.9 Peringatan sesi Hermes panjang (U128, AC109; 09-12)

**Kontrak desain (K40; AFD S24, DBD D-46, BSD §12.7, IPD T105)**

- Discovery: cari `~/.hermes/state.db` dulu sebagai `default`, lalu `~/.hermes/profiles/*/state.db`. Pakai
  nama folder untuk profil bernama. Resolusi realpath untuk berkas DB, bukan hanya direktori; satu realpath
  dibaca sekali, akar menang atas alias. Tanpa daftar nama tetap atau pencocokan nama bot: `yupus`/Piplup
  dan profil baru ikut lewat jalur yang sama. DB yang tidak bisa diresolusi tidak menghentikan discovery.
- Gunakan metadata tabel `sessions` saja. Syarat: `source = 'telegram'`, `ended_at IS NULL`, `message_count > 300`,
  dan `COALESCE(archived, 0) = 0` serta `COALESCE(hidden, 0) = 0`. Hitungan null tidak ikut. Ini heuristik jumlah
  pesan tersimpan, bukan ukuran token atau kepenuhan konteks model.
- Aktivitas = `COALESCE(last_activity_at, started_at)`. Skema Hermes (`persistence/sqlite/_schema_ddl.py:145–148,167–169`
  di sumber Hermes Agent) mendefinisikan `last_activity_at` sebagai `REAL` nullable dan `started_at` sebagai
  `REAL NOT NULL`. Penulis `touch_session_activity` dan `insert_session_row_in_transaction` memakai `time.time()`
  (Unix epoch dalam detik, dapat pecahan). Aktivitas bisa tercatat tanpa pesan baru. Jika keduanya null pada
  data yang menyimpang, baris tidak ikut. Jika kolom yang diperlukan tidak ada, lewati DB tersebut; fallback
  berlaku untuk nilai null, bukan kolom hilang. Ambil `NOW` sekali per snapshot. Uji `NOW - 172800 <= aktivitas <= NOW`
  pada nilai sumber tanpa pembulatan tampilan. Jendela bergulir, bukan dua tanggal kalender; cutoff dan `NOW`
  inklusif, timestamp masa depan tidak ikut. Jangan ganti timestamp masa depan dengan `started_at`.
- Saring sebelum mengurutkan menurut jumlah pesan menurun. Sisakan semua baris yang memenuhi syarat; jangan
  pakai top-20 sebelum filter atau potong hasilnya sesudah filter. Belum ada pengukuran latensi. Beri batas
  tunggu per DB agar satu pembacaan gagal tidak menahan seluruh papan; ukur sebelum menetapkan anggaran waktu.
- Baca DB yang sudah ada dengan SQLite read-only (`mode=ro`); jangan buat DB, tulis, atau migrasikan skema.
  DB hilang, terkunci, rusak, atau tak kompatibel hanya menghilangkan hasil sumber itu. Tanpa Hermes atau
  tanpa hasil, `sessions: []` di host. Papan lain dan kode keluar papan tetap normal bila hanya sumber ini gagal.
  Tidak ada `/new`, hapus, pemadatan otomatis, atau tulis ke data, config, cron, dan profil Hermes.
- Gunakan `board --json` dan snapshot `state/board.json` pada host, melalui alur app/web yang sudah ada. Di web
  hanya jalur login host yang boleh memuat daftar. Pertahankan allow-list worker BSD §12.3; hapus `sessions`
  dari salinan web publik. Jangan salin nilai atau metadata baru fitur ini ke kartu, bagian papan lain, cache
  kirim, atau payload worker/publik. Adaptor kartu `src_hermes_chat` yang sudah ada tetap terpisah.
- `link` opsional (BSD §12.7): butuh bukti URL asli dari sumber yang dapat diverifikasi; ID chat/topik, judul,
  atau bentuk `@handle` saja bukan bukti. Jika sumber tidak memberi bukti, `null`. Di app dan web, perlakukan
  judul/profil sebagai teks dan validasi URL sebelum membentuk kontrol tautan: HTTPS, host tepat `t.me`, tanpa
  userinfo atau port eksplisit, dan tujuan chat/topik yang didukung bukti. Tolak skema/host lain atau URL rusak.

**Status implementasi (t_c84abc82, 09-12)**

- `hermes_dbs` memakai realpath berkas DB, dedup per realpath, akar menang atas alias (folder maupun berkas).
  `hermes_sessions` membaca `sessions` dengan `between NOW - 172800 and NOW` (inklusif, tanpa pembulatan, tanpa
  `LIMIT`) dan tidak memilih kolom tautan. `board_json` mengambil `NOW` lewat `qnow` (jam tetap `SIDEKICK_CLOCK`
  di tes) dan hanya di peran host mengisi `sessions`; `sq` menerima batas tunggu `SQ_TO` per DB.
- `link` selalu `null` dari CLI: proyeksi `sessions` tidak membawa URL asli, dan `@handle`/ID chat bukan bukti.
  App (`Board.tgLink`) dan web (`tgURL`) tetap memvalidasi HTTPS, host tepat `t.me`, tanpa userinfo/port, dan
  bentuk handle/topik sebelum membentuk kontrol; URL lain ditolak, tidak ada URL pengganti yang dibuat.
- Batas host-only berlaku juga pada jalur CLI langsung: `board` di peran worker menghasilkan `sessions: []`.
  Salinan worker, payload SSH dan salinan web publik tetap tanpa kunci itu; allow-list BSD §12.3 tidak berubah.
- Bukti 09-12: `cli/tests/v14.sh` T-56.01–17 lulus (HOME dan DB sintetis, jam tetap), `cli/tests/cli.sh` lulus,
  `app/build.sh` lulus termasuk selftest `Board.tgLink`. Uji dua Mac, build rilis dan review desain Leo belum.

#### T-56 Matriks sintetis AC109 (dijalankan 09-12: `cli/tests/v14.sh`)

Pakai HOME dan DB sintetis serta jam tetap. Kecuali jika disebut lain, baris pembanding berasal dari Telegram,
masih terbuka, tidak diarsipkan/disembunyikan, berisi 301 pesan, dan `last_activity_at = NOW - 1`.

| Sub-ID | Masukan/tindakan sintetis | Hasil yang harus diperiksa |
|---|---|---|
| T-56.01 | Hitungan `300`, `301`, dan null; kondisi lain sama | Hanya `301` tampil; jumlahnya sama dengan metadata DB |
| T-56.02 | Aktivitas tepat `NOW - 172800` | Masuk; cutoff inklusif |
| T-56.03 | Aktivitas `NOW - 172800 - 0.25` | Tidak masuk; jangan bulatkan sebelum filter |
| T-56.04 | Aktivitas `NOW - 172800 + 0.25` | Masuk |
| T-56.05 | Aktivitas `NOW` dan `NOW + 0.25`; waktu mulai keduanya lama | Tepat `NOW` masuk; yang di masa depan tidak masuk |
| T-56.06 | `last_activity_at` null dengan `started_at` di cutoff, lalu di luar cutoff; baris menyimpang dengan keduanya null; baris punya aktivitas sebelum cutoff tapi waktu mulai baru | Hanya yang fallback-nya tepat di cutoff masuk; aktivitas non-null menang atas waktu mulai |
| T-56.07 | Baris dengan `ended_at` berisi angka; baris terbuka `source='cron'` atau `source='cli'`; masing-masing `archived=1` atau `hidden=1`; satu baris kedua flag null | Semua pengecualian tidak masuk; flag null diperlakukan sebagai 0 |
| T-56.08 | HOME dengan DB akar, profil `yupus` (Piplup), profil bernama baru, alias direktori ke akar dan alias berkas DB ke akar | Satu baris untuk setiap sesi layak dari DB berbeda; `default` muncul sekali per sesi; profil baru ditemukan tanpa pengaturan |
| T-56.09 | Lebih dari 20 baris tak layak dengan hitungan tinggi dan 21 baris layak di satu DB | Semua 21 tetap ada, urut jumlah pesan menurun |
| T-56.10 | Judul null/kosong; ID chat numerik, judul mirip handle, atau `@handle`/thread tanpa bukti URL | Profil dan jumlah tetap tampil, nama kosong tidak diganti; `link: null`, tanpa kontrol tautan |
| T-56.11 | HOME tanpa Hermes, lalu tree profil ada tetapi hanya DB hilang | `sessions: []` di host; bagian tersembunyi, tidak ada DB yang dibuat |
| T-56.12 | Satu DB terkunci melebihi batas baca, satu rusak, satu tanpa kolom wajib dan satu sehat | Lewati hanya sumber gagal; baris sumber sehat dan snapshot papan tetap ada |
| T-56.13 | Sumber kartu dan blok Mesin/antrean sehat; ulangi saat tidak ada Hermes, satu DB gagal, dan semua DB gagal | Isi, hitungan kartu, dan alur papan lain tetap normal; fitur tidak menambah notifikasi atau aksi kartu |
| T-56.14 | Profil/judul dengan markup sintetis, tanda kutip dan `&`, di app serta web login | Isi tampil sebagai teks, bukan HTML, markup, atau atribut aktif |
| T-56.15 | Stub metadata dengan URL chat asli sintetis yang tervalidasi; bandingkan nilai kosong, skema lain, host mirip `t.me`, URL berkredensial/berport, dan URL rusak | Hanya URL terbukti dan valid mendapat kontrol Telegram; validasi di app dan web, tanpa membuat URL pengganti |
| T-56.16 | Pantau pembacaan dan perubahan berkas pada DB yang ada, DB hilang, dan DB bermasalah; tandai isi pesan sintetis | Hanya akses read-only ke metadata sesi, tidak ada DB baru atau perubahan Hermes; isi pesan tak dibaca/keluar, tidak ada `/new`, hapus, atau compact |
| T-56.17 | Sisipkan penanda unik pada semua field sesi dan kunci baru tiruan di root serta objek papan; periksa cache dan payload SSH worker, UI/CLI worker, JSON publik dan respons web tanpa login | Allow-list worker tetap sama dan kunci tak bernama tidak ikut; tak ada `sessions` atau nilai fitur dalam payload worker/publik, termasuk bila worker punya DB sendiri. Web login host menerima daftar; endpoint login tetap menolak akses tanpa sesi |

Matriks ini dijalankan 09-12 oleh `cli/tests/v14.sh` dengan HOME dan DB sintetis serta jam tetap; semua baris lulus.
Ini bukan uji dua Mac, pengukuran latensi, build rilis, atau review desain.

### 19.10 Kembali ke versi lama, item login cadangan, ikon Dock (U129–U131; 10-12)

**Kontrak desain (AFD S25, DBD D-47/D-48, BSD §12.8/§12.9, IPD T106)**

- Undo satu langkah. Sumber kebenaran = keberadaan `<bundle>.old`. Periksa app sekarang ada, `.old` ada, dan
  `CFBundleShortVersionString` `.old` terbaca **sebelum** memindahkan apa pun; gagal di tahap periksa tidak boleh
  meninggalkan app setengah tertukar. Pemindahan memakai dua `mv` dengan pemulihan bila langkah kedua gagal.
  App yang lebih baru dihapus, bukan diarsipkan: unduhan ulang adalah jalan pulang.
- Urutan app berjalan: quit → tunggu (≤15 dtk, `pgrep -x Sidekick`) → `open`. Kode keluar `open` tidak boleh
  menentukan hasil; undo yang berhasil tetap 0 dan hanya menulis satu baris saran. Tanpa app berjalan tidak ada
  quit/open sama sekali.
- Jalur app memakai perintah CLI yang sama (bukan kode Swift kedua), menulis keluaran ke log `update.log` yang
  sudah dibaca pembaca tahap A46, dan memakai tahap `Going back…`. Tombol hanya untuk host dan hanya saat `.old` ada;
  worker tidak menampilkan tombol.
- Item login: coba `SMAppService.mainApp.register()` dulu; cadangan agen login hanya setelah galat. Berkas agen
  ditulis atomik dengan nama tetap; `unregister()` dan hapus berkas keduanya dijalankan saat saklar mati, dan status
  saklar membaca dua sumber (item login atau berkas agen). Tidak ada daemon, `KeepAlive`, atau `watch` dari agen itu.
- Ikon Dock: `LSUIElement` tetap `true` supaya peluncuran tidak membuka jendela; kebijakan `.regular` diminta sesudah
  peluncuran, dan `applicationShouldHandleReopen` membuka Ringkasan hanya bila tidak ada jendela terlihat. Tidak ada
  lencana, item menu, atau jendela tambahan. Kebijakan berlaku untuk semua peran sampai ada kunci config.

**Status implementasi (10-12)**

- `update_back()` di `cli/sidekick` (§12.8), tombol dan dialog di `app/Sources/Update.swift`; tes `cli/tests/cli.sh`:
  undo berhasil dengan app 1.3.7 dan `.old`/`.new` hilang, lalu tanpa `.old` keluar 4 dan app tidak berubah.
- `app/Sources/Screens.swift` (U130) dan `app/Sources/App.swift` (U131). Keduanya hanya di app, tanpa perintah CLI;
  bukti = `app/build.sh` (selftest + string ID lengkap) dan pengukuran pada build terpasang nomor 13–14.
- T-57.01 `update back` dengan `.old` bertanda 1.3.7 dan app 1.3.9 → app jadi 1.3.7, `.old` dan `.new` tidak ada, keluar 0.
- T-57.02 `update back` tanpa `.old` → keluar 4, versi app tidak berubah.
- T-57.03 `update back` dengan `.old` tanpa `Info.plist` terbaca → keluar 1, app tidak berubah (belum ada tes; jalankan manual sekali).
- T-57.04 `open` menolak membuka bundle sesudah undo → keluar 0 dan satu baris saran (belum ada tes; jalankan manual sekali).
- T-57.05 (manual, belum) U130/U131 di dua Mac: saklar login menghasilkan agen yang membuka app sesudah login,
  dan klik ikon Dock membuka Ringkasan. Belum dijalankan.

### 19.11 Papan lebar di web dan Segarkan app (U132, U133; 10-12)

**Kontrak desain (AFD S26, DBD D-49, BSD §12.10, IPD T107)**

- Satu ambang, satu tata letak: `matchMedia('(min-width: 1000px)')`. Tidak ada deteksi perangkat, parameter URL,
  atau kunci config. Perubahan lebar memicu `render()` sekali, bukan muat ulang halaman; data yang sudah ada dipakai.
- Di atas ambang semua kolom tampil dan bar tab tidak dirender sama sekali (`if (!wide())`), bukan disembunyikan
  dengan CSS saja — supaya tidak ada kontrol tab yang tak terlihat tapi masih bisa difokus.
- Semantik aksesibilitas ikut berganti: `role=region` + `aria-labelledby` judul kolom saat lebar, `role=tabpanel`
  + `aria-labelledby` tab saat sempit. Jangan biarkan panel menunjuk tab yang tidak ada.
- Segarkan = `refresh(force: true)`. Ia melewati salinan papan di disk supaya hasilnya bisa berbeda dari tampilan
  sebelumnya, dan memuat ulang kuota di luar jadwal `quota.minutes`. Jangan tambahkan panggilan `watch --once` atau
  permintaan jaringan baru: yang dibaca ulang adalah data lokal.
- Tombol ada di toolbar jendela, bukan halaman, supaya arti dan letaknya sama di semua halaman. Tidak ada spanduk,
  dialog, atau notifikasi "sudah diperbarui".

**Status implementasi (10-12)**

- `cli/web/index.html` (+16/−3): `wide()`, CSS `@media (min-width:1000px)`, bar tab bersyarat, `select()` aman,
  pendengar `change` di `boot()`.
- `app/Sources/Model.swift`: `refresh(force:)`; `app/Sources/Window.swift`: toolbar pindah ke `MainWindow`.
- T-58.01 (diukur 10-12, peramban 1280×900): empat kolom tampil (lebar 292 px masing-masing), `document.querySelectorAll('.tabs').length` = 0.
- T-58.02 (diukur 10-12, peramban 390×844): bar tab ada, hanya `col-decide` tampil, `aria-label` tab terbaca.
- T-58.03 (belum): putar iPad / ubah lebar jendela → gambar ulang tanpa muat ulang. Logika ada, uji manual belum.
- T-58.04 (belum): klik Segarkan di app → panggilan `sidekick board --json` baru. Belum ada tes otomatis; buktinya
  baru build + selftest 671 string + dua suite CLI hijau.
- T-58.05 (U134, belum): klik Segarkan → roda berputar ≥0,6 dtk, tombol tidak bisa ditekan dua kali, baris
  `Dicek HH:MM` tampil lalu hilang; pembaca layar mengumumkan sekali. Logika ada di `refreshNow()`; uji lihat manual belum.

### 19.12 Sub-agent di kartu chat induk (U141; 15-12)
- `src_hermes_chat`: CTE baru `subs` = `sessions` bersumber `subagent`, `ended_at IS NULL`, di-join ke `recent`
  (sesi dengan pesan > `NOW-600`), dikelompokkan per `parent_session_id`. Kartu terpilih kalau punya pesan baru,
  pertanyaan `clarify` terbuka, **atau** `subs` ≥1. jq menambah `{subs}` hanya bila >0.
- Kenapa ke induk, bukan kartu sendiri: satu profil sudah punya 225 sesi sub-agent; satu kartu per sub-agent membanjiri
  kolom Bekerja. Kenapa recency, bukan `ended_at` saja: ada sesi sub-agent 23-11 yang masih `ended_at` kosong.
- Kinerja: satu CTE di atas `recent` (≤3000 baris per profil), tanpa pindaian tabel `messages` tambahan.
- Batas yang diketahui: induk yang dikompresi saat sub-agent masih jalan sudah `ended_at`, jadi hitungannya tidak
  pindah ke sesi lanjutannya (perbaikan: ikuti rantai `parent_session_id` sesi induk). Sub-agent milik worker Kanban
  tidak tampil (PRD §44, TERBUKA).

### 19.13 Sub-agent omp dan worker Kanban (U142, U143; 15-12)
- `omp_subs <folder sesi>`: `find -mmin -10` atas `*.jsonl` kecuali `changes.jsonl`, lalu `tail -n 1 | jq -e` per
  berkas; hanya berkas yang baru ditulis yang dibaca, jadi biayanya sebanding dengan tugas aktif, bukan riwayat.
  Baris terakhir yang bukan JSON (sedang ditulis) dihitung aktif.
- `board_json`: `$sb` = `{d: _dir, n: subs}` dari kartu bukan Orca; kartu Orca bukan done menjumlahkan `$sb` dengan
  `_dir` sama sebelum `_dir` dihapus. Pengecekan diam 2 jam melewati kartu dengan `subs` ≥1, karena induk omp tidak
  menulis selama menunggu tugasnya.
- `kanban_subs`: satu query per `state.db`, jendela 3000 pesan seperti `src_hermes_chat`; subquery `instr` hanya
  untuk induk kanban yang punya sub-agent aktif. Galat `sq` dibuang (stderr adaptor tampil sebagai `error` sumber).
- Bukti data 15-12 (baca-saja): pada riwayat satu profil, 16 sub-agent worker Kanban dari 9 sesi; header di awal
  prompt hanya cocok 6 sesi (12 sub-agent) karena 3 prompt diawali skill; dengan `instr` 9 sesi, 16 sub-agent.
- Tes kunci MCP (`locks released after MCP timeout`) diubah ke "tidak ada pemegang hidup" dengan tunggu ≤5 dtk:
  kunci = symlink pid dan `locked()` menganggap pid mati bebas. CI gagal 2/2 di `1b64443` dengan cek folder kosong.

### 19.14 Owner command tanpa path (U144; 17-12)
- `own` di `CLEAN_SH`: sesudah `" (owner command: …)"` dibuang, hanya entri berawalan `/` yang dihitung ke
  `outside known caches`. Label tanpa path (`brew cleanup`, Mole 1.76) adalah catatan langkah Mole sendiri, bukan
  path, jadi tidak bisa dibandingkan dengan daftar cache mana pun. Daftar izin path tidak berubah.
- Tes AC122: baris `brew cleanup (owner command: 15.3MB)` di `extra` lolos (exit 0); `$CH/Documents
  (owner command: rogue)` tetap exit 1 "outside known caches".

### 19.15 Pembersih worker dan disk penuh (U145–U148; 28-12, belum dirilis)
- U145, `CLEAN_SH`: daftar `ni` masuk ke array bash baris demi baris, bukan dipecah di spasi, dan bertambah di tiap
  putaran (paling banyak 3 uji kering ulang).
- U146, `WORK_SH`: jalan lewat ssh sebelum Mole, di bawah klaim `--exclusive` yang sama, jadi Mole yang gagal tidak
  menahan pembuangan. Job yang tercatat di `running.json` memegang slot, jadi klaim itu gagal (exit 4) dan tidak ada
  folder yang dihapus. `lsof` dibatasi 120 dtk; daftar yang tidak memuat folder kerja sendiri dianggap gagal: semua
  folder dihitung `kept`, baris `work` tetap dicetak, dan skrip keluar 1 kecuali `kept` 0. Nama di luar
  `[A-Za-z0-9._-]` (kecuali awalan `+<pid>-` di bawah) dan symlink dilewati. Hanya di worker.
  - Menghapus: job bisa mulai sesudah semua syarat diperiksa, jadi folder dulu diganti namanya menjadi
    `+<pid>-<nama>` (atomik; job baru membuat folder baru). `run` mengganti `+` di nama proyek dengan `_`, jadi tidak
    ada job yang memakai nama itu. Lalu tiap nama `syncExclude` dihapus secara harfiah (kosong, `.`, `..`, dan yang
    memuat `/` dilewati), dan `rmdir` membuang folder yang sudah kosong. `rmdir` gagal = ada isi lain: folder tetap
    bernama `+…`, dihitung `kept`, dan diperiksa lagi oleh pembersihan berikutnya tanpa diganti namanya lagi.
    Nama lama tidak dikembalikan, karena job berikutnya mengirim ke nama itu dengan `rsync --delete` dan isinya akan
    terhapus.
  - Umur: `rsync -a` memberi folder kerja tanggal folder sumber, jadi `wclean` menjalankan `touch .` di akhir tiap job.
- U147: `clean()` menulis `last.autoFailed` `true` kalau pembersihan ini gagal dan (`--auto` atau `last` sebelumnya
  sudah memilikinya); pembersihan yang berhasil tidak menulisnya. `hjson` memasukkan `clean` ke `warn[]` dari field itu
  saja. Pesan Telegram memakai jalur `watch` yang sudah ada untuk kunci peringatan baru. `WORK_SH` yang keluar bukan 0
  (ssh putus, atau daftar `lsof` gagal selagi ada folder kerja) dengan Mole yang berhasil = exit 1,
  `old run folders not checked (exit <n>)`; kalau Mole juga gagal, galat Mole yang tampil. `clean check` menambah
  `last cleanup failed: <sebab>`.
- U148, `run`: `df -k ~` dibaca sesudah worker dipilih dan sekali lagi sesudah antrean. Angka yang tidak terbaca =
  job dikirim seperti sebelumnya. Satu worker penuh, yang lain sibuk, dan `queue.waitMinutes` 0 = ditolak, juga dengan
  `--auto`. Batasan: disk yang penuh selama antre langsung menolak job tanpa mencoba worker lain.
- Tes: `rust/tests/compat` tidak diubah. Tiruan tambahan (`mo` dengan `~/.fm/next`, `df` dengan `~/.dfk`, `lsof`, `du`,
  `ssh`) ditulis `clean.rs` dan `run.rs` di folder sementara mereka sendiri.

### 19.16 Memori jendela utama (U149; 28-12, belum dirilis)
- Sebab 1: di macOS 27 sebuah view menyimpan `NSKeyValueDependency` untuk tiap subview yang pernah ia punya sampai view
  itu sendiri dibebaskan. Halaman, sidebar, dan kaki jendela diisi ulang di view yang hidup selama jendela ada.
  Perbaikan: `ui::fresh` memberi satu wadah baru per gambar, dan wadah lama pergi bersama catatannya.
- Sebab 2: satu poll menerbitkan sekitar 6 salinan data dan tiap salinan digambar. Di Mac yang sibuk gambar lebih lambat
  daripada data masuk, antrean utama menumpuk (sampai 24), dan halaman lama baru dibebaskan sesudah antrean kosong.
  Perbaikan: `put_next` menyimpan salinan terbaru saja, dan tiap gambar punya `autoreleasepool` sendiri.
- Batasan: selama satu kolom sedang diketik, wadah yang sama dipakai ulang supaya kursor dan IME bertahan. Catatannya
  menumpuk sampai gambar pertama sesudah selesai mengetik.
