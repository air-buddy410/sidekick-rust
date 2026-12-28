# IPD — Sidekick

- Pemilik: pemilik proyek · Penyusun & pelaksana: maintainer · Desain: desainer · Versi 1.3 · 2026-12-01 · Status: draft 1.3; lingkup v1.0 disetujui pemilik (K9); v1.1: T22–T24 dan T26 selesai, T25 sebagian, T27–T30 belum; v1.2: dirilis 01-12 (v1.2.0); v1.3: T40 draft, direvisi sesudah jawaban pemilik 01-12, 02-12, dan 03-12 (PRD K20–K27); T45 selesai 02-12 (sisa: DBD D-36); uji T41 sebagian jalan 02-12; tugas CLI, app, dan web v1.3 dibangun 02-12 dan 03-12, direview desainer 03-12 (sepuluh temuan, semuanya lulus cek ulang), dan digabung ke `main` 03-12; v1.3.0 dirilis 03-12, 1.3.1 pada 03-12, dan 1.3.2 pada 04-12 (T53 selesai); T56 selesai 03-12, T58 berjalan, sisa TRD T-35 terbuka; v1.3.3 (PRD K28 dan K29, 04-12): Q46–Q55 dijawab, T60 draft, T61–T68 belum mulai, T65 tidak lagi menunggu desainer; warna kuota (PRD K30, 04-12): T69 draft, T70–T72 belum mulai; sesudah itu, 04-12: 1.3.3 dan 1.3.4 dirilis, dan status T60–T72 yang berlaku ada di bagian v1.3.5; v1.3.5 (PRD K31, 04-12): T73 draft, T74–T84 belum mulai; PRD K32 (05-12): Q58–Q65 dijawab dengan usulnya, tugas T74–T78 dan uji disesuaikan, Q66 dan DBD D-39 terbuka; v1.3.5 bertag dan dirilis 05-12; v1.3.6 (PRD K33, 05-12): T85 draft, T86 ada di pohon kerja, T87 dan T88 belum; PRD K34 (05-12): Q67 dijawab, T85 dan T86 diperluas, bagian K33 di-commit pada `0ae23ea`, perluasan K34 di pohon kerja; sesudah itu, 05-12: v1.3.6 dirilis (tag pada `55525a4`); v1.4 (PRD K35, 07-12): lingkup disetujui pemilik, T89 draft, T90–T100 belum mulai, rincian tugas usul penyusun dan belum ditinjau; PRD K36 (07-12 ±18:3x WITA): Q68–Q73 dijawab pemilik, T89 diperbarui, T97 mengikuti antrean dan T98 kolom ps; rincian teknis tetap usul penyusun sampai ringkasan disetujui; izin pemilik per langkah untuk pemasangan dan `auto on` tetap berlaku
- Disusun bersama agen LLM (Claude Fable 5.2).
- Gerbang: T2–T9 selesai dan terkirim di v0.1.x. v1.0: T10 (revisi dokumen dan brief desain) jalan lebih dulu; T14
  mendapat cek pola privat yang sudah disetujui K9b; T16 dan T18 menunggu arah desainer untuk Papan dan halaman web.
- Hash commit di tabel (mis. `e7c04cc`) menunjuk riwayat internal sebelum T7a; repo ini mulai dari satu commit akar.

## Tahap & tugas
| ID | Tugas | Kebutuhan | Bergantung | Pemilik | Status | Uji / bukti |
|---|---|---|---|---|---|---|
| T0 | Prototipe status menu bar (SwiftBar) host + worker | R1–R7, R16 | — | maintainer | **selesai 27-11** | prototipe SwiftBar jalan; temuan nyata: tunnel mati terdeteksi & diperbaiki |
| T1 | Enam dokumen draft | semua | — | maintainer | **selesai 27-11** (draft) | berkas ini |
| T2 | CLI `sidekick` generik dari 3 skrip lama pemilik, config.json, jobs.jsonl, multi-worker (pilih, kunci, saklar per worker) | R11–R14, R17–R19, BSD | T1 disetujui ("Gas T2", pemilik 27-11) | maintainer | **selesai 27-11** | `cli/tests/cli.sh` 27/27 lulus (AC2, AC3, AC4, AC7, worker palsu); nyata ke MacBook: render Hyperframes 46,7 dtk video 16,8 dtk, saklar off→host, find-cable, tools |
| T3 | Pembungkus kompatibel (skrip lama → `sidekick run`) | BSD §5 | T2 | maintainer | **selesai 27-11** ("gas", pemilik) | 3 skrip lama jadi pembungkus; saklar off→host, on→MacBook, proxy model lewat job "ok", /tmp ditolak rc 3; cadangan skrip lama disimpan di luar repo |
| T4 | Brief & desain UI | DBD §3–6 | T1 | **desainer** | dikirim 27-11 | DBD terisi + mockup S1–S7 |
| T5 | App SwiftUI: menu bar + jendela 4 bagian, poller, notifikasi | R1–R10, R15–R17 | T2, T4 | maintainer | **selesai 27-11** (e7c04cc, lulus review desainer v3d; tes CLI 40/40 ×3 di bawah beban, bf29e88) | AC1, AC5; contrast-check |
| T6 | S5 Alat, S6 Pengaturan, S7 Penyiapan pertama + SMAppService | R10, R13, R14, R17 | T5 | maintainer | **selesai 28-11** (review desainer: catatan kecil radio Peran S7, diperbaiki di T7a) | S7 dari SIDEKICK_HOME kosong sampai `doctor` exit 0 (MacBook nyata); tes CLI 47/47; 32 tangkapan (di luar repo) |
| T7a | Repo `air-buddy410/sidekick` PRIVAT siap publik: docs tanpa data rumah, riwayat baru (satu commit akar, author noreply), README EN/ID, LICENSE MIT, contoh `~/.ssh/config`, CI build GitHub-hosted, radio Peran S7 ≥3:1 | G4 | T5 | maintainer | **selesai 28-11** (privat) | AC6 `tools/check-private.sh` exit 0 (33 pola, pohon + riwayat main); tes CLI 47/47; `app/build.sh` + selftest lulus lokal; CI hijau https://github.com/air-buddy410/sidekick/actions/runs/46108703061 (run pertama di `macos-26` gagal: compiler Xcode 26.6 crash, pindah ke `xcode-27`); radio Peran S7 1,24:1 → segmented 5,31:1 / 3,36:1 |
| T7b | Buka repo ke publik + branch protection yang menuntut CI | G4 | T7a | maintainer | **selesai 28-11** (pemilik: "Begitu T7 lulus audit bersih; rilis v0.1 tetap tunggu logo") | `gh repo view` visibility=PUBLIC; check-private.sh ulang exit 0 |
| T8 | Logo final v4 dari desainer dipasang, lalu rilis v0.1: zip/DMG ad-hoc signed, tanpa notarisasi (Q1) | — | T7a, logo v4 | maintainer | **selesai 29-11**: logo final + glyph v4 terpasang (PR #1); `tools/release.sh` → zip + dmg + SHA256SUMS; zip dan dmg diekstrak/dipasang ulang: codesign valid, selftest ok, tanpa data rumah; Gatekeeper menolak salinan berkarantina (sesuai Q1, cara buka di README) | unduh di Mac lain, buka, penyiapan selesai |
| T6b | (**selesai 27-11**, 49b3c9b: doctor 10/10, MCP 5 tool dipanggil `claude -p`) Pasang & pakai lewat agen LLM: `INSTALL-AGENT.md` (langkah untuk Claude Code/Codex/Gemini CLI; sandi & sudo tetap diketik pengguna), `sidekick doctor [--json]` (cek semua prasyarat + perintah perbaikan), `sidekick mcp` (server MCP stdio: status, check, switch, run, tools; `run` wajib folder di dataRoot) | PRD Q6 | T2 | maintainer | selesai 27-11 (tes 40/40; `claude -p` memanggil status) | agen bersih memasang dari README sampai `doctor` lulus; MCP Inspector/Claude Code memanggil 5 tool; tes MCP di `cli/tests/` |
| T9 | Ganti SwiftBar di Mac mini & MacBook dengan Sidekick | — | T7a (build lokal; pasang ulang sesudah T8) | maintainer | **selesai 29-11**: app v0.1.0 dari rilis terpasang di kedua Mac, buka saat login ON di keduanya; SwiftBar dihentikan dan dikeluarkan dari Login Items (app + plugin tidak dihapus = jalan mundur); saklar off→`off manual`, on→`on cable`; job uji dari CLI bundel jalan di worker dan masuk riwayat | SwiftBar dilepas; status sama |

## Pengujian
- CLI: skrip bash `tests/cli.sh` dengan worker palsu (`SIDEKICK_FAKE_WORKER=localhost`) + satu uji nyata ke MacBook.
- Multi-worker (AC7): MacBook nyata + Mac mini sebagai worker uji lewat `ssh localhost` = 2 worker; worker ketiga
  hanya diuji palsu sampai ada Mac ketiga.
- App: `app/build.sh` + selftest (`Sidekick.app/Contents/MacOS/Sidekick --selftest`); uji manual per AC di PRD §6 dengan
  tangkapan layar mode demo (data palsu). CI: `.github/workflows/build.yml` (runner GitHub-hosted macOS).
- Data rumah (AC6): `tools/check-private.sh` sebelum setiap push.
- Bukti acuan yang sudah ada (27-11): render Hyperframes reels 46,7 dtk → worker 20,7 dtk vs host 46,1 dtk,
  hasil 1080×1920 30 fps 1400 frame (log uji di luar repo).

## Rilis & jalan mundur
- Rilis = tag git + artefak GitHub Release. Jalan mundur: pasang ulang rilis sebelumnya; config skema lama
  dipulihkan dari `config.json.bak-v<n>`.
- Di mesin pemilik: SwiftBar + skrip lama tetap ada sampai T9 lulus; T9 dibatalkan dengan menyalakan SwiftBar lagi.

## Perkiraan (penyusun, belum dikunci)
T2 ±9 jam (multi-worker +5) · T3 ±1 · T5 ±15 (multi-worker +5) · T6 ±4 · T7 ±3 · T8 ±2 · T9 ±1 →
±35 jam kerja maintainer, di luar waktu desainer.

## Pertanyaan terbuka
Q1–Q4 terjawab (PRD §8). Sisa gerbang: persetujuan enam dokumen oleh pemilik sebagai paket.

## v1.0 (29-11): tugas T10–T21
Spesifikasi, kriteria penerimaan, dan keputusan: `docs/SPEC-v1.md` (disetujui pemilik 29-11, dihapus setelah enam
dokumen ini menggantikannya).

| ID | Tugas | Kebutuhan | Bergantung | Pemilik | Status | Uji / bukti |
|---|---|---|---|---|---|---|
| T10 | Revisi enam dokumen ke v1.0 dan brief desain | semua v1.0 | spec disetujui | maintainer | **selesai 29-11** (dokumen ini) | enam dokumen memuat R20–R37 dan AC8–AC19 |
| T11 | Label pengirim, `claim`/`release`, `running.json` di worker, tes | R20, R21, R23 | T10 | maintainer | **selesai 29-11** (CLI): 25 cek baru di `cli/tests/cli.sh`, semua lulus; tampilan app = T17 | AC8, AC9 (bagian worker) |
| T12 | Versi alat, versi CLI agen, `files`, cek `doctor`, worker tiruan | R28–R31 | T11 | maintainer | **selesai 29-11** (R28–R30): 21 cek baru, semua lulus; `tools --json` ke MacBook nyata = angka §5.3 spec; sinkron otomatis R31 ikut `watch` (T13) | AC13 (kecuali "tidak jalan saat terkunci", di T13) |
| T13 | `watch`, Telegram (`set`, `link`, `test`), aturan notifikasi, ringkasan harian | R24–R27 | T11 | maintainer | **selesai 29-11** (CLI, R24–R26, R31): 28 cek baru dengan Telegram, Keychain, dan launchd tiruan; satu siklus di config pemilik 8,0 dtk (pertama, termasuk cek kesetaraan per jam) lalu 0,5 dtk; R27 notifikasi macOS ikut T17 | AC10, AC11, AC12, AC13 sisa |
| T14 | `board --json`, sembilan adaptor, fixture; ubah daftar pola privat (K9b) | R32, R33 | T11 | maintainer | **selesai 29-11** (CLI): 16 cek baru dengan fixture karangan per sumber, semua lulus; di host pemilik 9 sumber terbaca 2,3 dtk, 5 dari 5 putaran tanpa galat; `watch` menulis `board.json` tiap 60 dtk. T-2 dan T-11 tetap terbuka (belum ada agen yang sedang bertanya, belum ada sesi Codex/Antigravity baru) | AC14, AC15 (bagian berkas; bagian web = T16, klik di app = T18); `check-private.sh` exit 0 |
| T15 | `usage --json` dan tes | R36 | T10 | maintainer | **selesai 29-11** (CLI): 5 cek baru dengan fixture karangan, semua lulus (141 total); di host pemilik 9 baris provider/model sama persis dengan kueri sqlite manual, 0,10 dtk; `watch` mengisi `usage` di `board.json`; panel = T16/T18 | AC17 |
| T16 | Halaman web, server di `watch`, cek `doctor` | R37 | T13, T14, T15, desain | maintainer | **selesai 29-11** (CLI + halaman): `cli/web/index.html` opsi B dari DBD §8, tanpa data contoh dan tanpa `?tab=`/`?layout=`; `watch` menyajikan `state/web/` di 127.0.0.1:`web.port` (ruby httpd), `doctor` mengecek halaman + `tailscale serve`; 5 cek CLI baru (200, `../` ditolak, LAN 000, berhenti bersama `watch`); uji browser 22/22 (tab pertama Keputusan, angka Macet `fail`, 2 kolom ≥ 960, overflow 0 di 320–1280 dari 224 tampilan, kontras min 4,70:1 dari 5.664 simpul, keadaan memuat/galat/tidak tersedia, AC15). Bagian Tailscale AC16 = T20 | AC16, AC18 |
| T17 | App: label, log langsung, aturan notifikasi, mode worker | R20, R22, R23, R27 | T11 | maintainer | **selesai 29-11** (app): label di S2, tabel S3, Riwayat (kolom + cari), notifikasi; log langsung 5 baris (ekor 16 kB, tiap 2 dtk hanya saat Ringkasan tampil, job luar tanpa log); notifikasi macOS = aturan `watch` (U1, U2, quiet, worker diam U11); S10 dari `running.json`; 8 assert baru di selftest, `cli.sh` 141 ok; tangkapan demo 64 PNG; AC9 dengan worker asli belum diuji | AC9, AC10 |
| T18 | App: tab Papan, panel pemakaian, Pengaturan baru, dua bahasa | R34, R35, R36 | T14, T15, T17, desain | maintainer | **selesai 29-11** (app): S8 sesudah Ringkasan dengan hitungan decide, 4 kolom (2×2 < 900, 1 < 560), Sedang kerja per mesin, Selesai 5 + tampilkan lainnya, baris sumber gagal, panel Pemakaian + baris Sumber, laporan latar mati + tombol pasang; `board.json` dari `watch`, tanpa `watch` `board --json` hanya selama tab terlihat; `open` dijalankan tanpa shell; keyboard Tab/↑/↓/Return; selftest + `tools/capture-board.sh`. Pengaturan: bagian Telegram (token lewat stdin ke `telegram set`, tidak pernah dibaca balik; Sambungkan chat; Kirim uji; jam ringkasan; bahasa pesan) dan Papan dan halaman web (`web.port` + perintah `tailscale serve`, `board.exclude`); CLI menolak `summaryTime`/`lang` yang salah | AC18 |
| T19 | Perbaikan setelah review desainer | semua | T16–T18 | maintainer | belum | review desainer lulus |
| T20 | Integrasi di mesin pemilik: pengawas CI, label di pembungkus, bot Telegram, `tailscale serve`, config, `board.exclude`, runbook dan jalan mundur | semua | T11–T19 | maintainer | belum | satu job CI dan satu `run` nyata tampil di papan, web, dan Telegram |
| T21 | Rilis v1.0: README, INSTALL-AGENT, tag, dmg, pasang di kedua Mac | semua | T20 | maintainer | **selesai 30-11**: tag v1.0.0, rilis GitHub (dmg, zip, SHA256SUMS), app 1.0.0 di host dan worker | AC19 |

### Pengujian v1.0
- Fixture baru di `cli/tests/fixtures/`: `kanban.db` kecil, transkrip JSONL karangan untuk Claude Code, omp, Codex,
  `opencode.db` kecil, dan DB percakapan Antigravity. Tidak ada data sungguhan di repo.
- Telegram diuji ke endpoint tiruan lokal (`serve` bawaan), bukan bot sungguhan.
- Worker tiruan = `SIDEKICK_FAKE_WORKER` yang sudah ada, ditambah paket versi berbeda untuk R28.
- `tools/check-private.sh` wajib exit 0 sebelum setiap push.
- Target waktu: satu siklus `watch` ≤10 detik (AC19).

### Rilis dan jalan mundur v1.0
- Tiap modul: commit lokal, pasang di kedua Mac begitus tesnya lulus (K9a); rilis publik v1.0 sekali di akhir.
- Jalan mundur per modul: pasang ulang app rilis sebelumnya (CLI ikut di dalam bundle), `launchctl bootout` untuk
  `watch`, dan `config.json.bak-v1` kalau schema config berubah.
- Urutan pasang: T14 sebelum T16 (papan butuh adaptor), T17 setelah T13 (app butuh `board.json`).
- CLI yang terpasang di mesin pemilik adalah symlink ke berkas kerja di checkout utama; sebelum modul pertama digabung,
  symlink dipindah ke CLI di dalam app terpasang (butir ini masuk T11).

### Perkiraan v1.0
T10 3 · T11 5 · T12 7 · T13 9 · T14 13 · T15 2 · T16 5 · T17 6 · T18 12 · T19 4 · T20 4 · T21 4 = **±74 jam**
kerja maintainer, di luar waktu desainer.

## v1.1 (30-11): tugas T22–T30 (`clean`)
Kebutuhan R38–R48 dan AC20–AC27: PRD §17, §19. Gerbang: T23 ke atas menunggu tinjauan pemilik atas T22. Butir terbuka
PRD Q7–Q13 punya bawaan aman, jadi tidak menahan T23–T26 kalau pemilik mengizinkan mulai dengan bawaan itu; Q15
menahan T25 dan T30; D-1 sampai D-8 (DBD §10) menahan T28.

| ID | Tugas | Kebutuhan | Bergantung | Pemilik | Status | Uji / bukti |
|---|---|---|---|---|---|---|
| T22 | Revisi enam dokumen ke v1.1 | semua v1.1 | K10–K14 | maintainer | **selesai 30-11**: disetujui lewat ringkasan (K15 "aku ikut saran") | enam dokumen memuat R38–R48 dan AC20–AC27 |
| T23 | Tiruan `mo` di tes; `clean check` dan `--json`; `state/clean/`; kunci `clean.*` dan validasinya | R38, R40 | T22 ditinjau | maintainer | **selesai 30-11** (581334f): tiruan `mo`, `clean check [--json]`, `state/clean/`, validasi `clean.*` | AC20 |
| T24 | Blok daftar lindung, cek daftar dry-run, saringan git-ignore, `clean run` (claim/release, batas waktu, prioritas latar), kode keluar | R39–R41, R43, R48 | T23; Q9, Q10 | maintainer | **selesai 30-11** (581334f): blok daftar lindung + salin bawaan Mole, saringan git-ignore, cek daftar & Items, claim/release, timeout + `taskpolicy -b`, kode 0/1/4 | AC21, AC22, AC27 |
| T25 | Mole di `doctor` dan `tools`: cara mencari `mo`, baris `doctor` | R45, R46 | T23; Q15, T-13 | maintainer | **selesai sebagian 30-11**: baris `doctor` mole host & worker (`mo` dicari juga di /usr/local/bin, T-13). Mole TETAP di `tools.exclude`: K15 memakai Mole skrip di worker, jadi `tools sync` tidak boleh memasang versi Homebrew | AC25 |
| T26 | `watch_clean`: ambang, `minHours`, arti diam, Telegram, permintaan dari app | R42, R43 | T24; Q8, Q11, Q12, T-17 | maintainer | **selesai 30-11** (581334f): `watch_clean` (ambang, `minHours`, host diam = tanpa job + beban < inti, dilepas ke latar), Telegram ≥ `notifyGB`; permintaan dari app belum (ikut T28) | AC23, AC24; AC19 tetap ≤10 dtk |
| T27 | Brief ke desainer dan arah tampilan clean | R44 | T22 | **desainer** | belum | DBD §10 terisi |
| T28 | App: tampilan clean, dua bahasa, mode demo, selftest | R44 | T23, T24, T27 | maintainer | belum | AC26; review desainer |
| T29 | Purge: pembaca dry-run dengan fixture (T-12), `clean.purge`, patok versi Mole, `run --all` | R40, R47 | T24; Q7 | maintainer | belum | T-12 lulus; AC21 untuk artefak build |
| T30 | Integrasi di mesin pemilik dan rilis v1.1: Mole di worker (Q15), `mole` keluar dari `tools.exclude`, ukur T-14, satu `clean run` tangan per Mac, `clean.auto`, README dan INSTALL-AGENT, tag, dmg | semua | T23–T29; izin pemilik per langkah | maintainer | belum | G8–G10 di kedua Mac; nol REMOVED di daftar lindung menurut catatan Mole |

### Pengujian v1.1
- Tiruan `mo` = fungsi bash yang diekspor di `cli/tests/cli.sh`, pola `brew`/`npm`/`uv` (`cli/tests/cli.sh:19`–`23`).
  Isinya: `--version` membaca `~/.fi/mo-version` (tidak ada berkas = Mole tidak terpasang); `clean --dry-run` menulis
  `~/.config/mole/clean-list.txt` dari `~/.fi/mo-clean`; `clean` tanpa `--dry-run` menghapus path di daftar itu kecuali
  yang cocok dengan baris whitelist; tiap panggilan dicatat ke `~/.fi/log`.
- Temuan penyusun (terukur 30-11): fungsi yang diekspor menang di `bash -c` dan di ssh tiruan
  (`cli/tests/fake-bin/ssh:11`), tetapi TIDAK kalau `mo` dijalankan langsung oleh `timeout` atau `taskpolicy`; di
  situ Mole asli yang jalan. Jadi kode memanggil `timeout … bash -c '… mo …'` dan menurunkan prioritas dengan
  `taskpolicy -b -p $$` di dalamnya. Folder `fake-bin` saja tidak cukup: `REMOTE_ENV` menaruh `/opt/homebrew/bin` di
  depan PATH (`cli/sidekick:13`).
- Sabuk kedua: semua tes `clean` jalan dengan `HOME` tiruan (pola `sk2`, `cli/tests/cli.sh:204`), dan satu cek
  memastikan `~/.config/mole` dan `~/Library/Logs/mole` asli tidak berubah selama tes.
- Fixture dibuat di dalam skrip tes seperti T14 (`cli/tests/cli.sh:335`): satu repo git karangan berisi `.next` dan
  `node_modules` yang di-ignore serta `build` yang tidak di-ignore; cache, Trash, dan log di HOME tiruan. Folder
  `cli/tests/fixtures/` yang disebut di Pengujian v1.0 tidak ada di repo.
- Uji kontrak Mole, dijalankan tangan sebelum rilis dan tiap Mole naik versi, tidak di CI: `mo clean --dry-run` dan
  `mo purge --dry-run` di HOME tiruan dengan proyek karangan, untuk memastikan bentuk `clean-list.txt` dan arti
  whitelist (TRD §13.2 butir 2, 4, 5) belum berubah. Hanya `--dry-run`.
- Tes yang ada: 152 baris cek `t` di `cli/tests/cli.sh`. Tidak dijalankan untuk T22, karena tidak ada kode yang berubah.
- `tools/check-private.sh` wajib exit 0 sebelum setiap push.

### Rilis dan jalan mundur v1.1
- Penghapusan Mole permanen (TRD §13.2 butir 7): jalan mundur hanya mencegah pembersihan berikutnya, tidak
  mengembalikan berkas. `[USUL]` U31, urutan pasang di tiap Mac: `clean check` dulu (baca-saja) dan pemilik melihat
  daftarnya; lalu satu `clean run` tangan; baru `clean.auto` dinyalakan.
- Urutan bangun: T23–T26 (CLI) sudah memenuhi G8 dan G9 tanpa app; T28 dan T29 menyusul. Tiap modul dipasang di kedua
  Mac begitu tesnya lulus (K9a), rilis publik v1.1 sekali di akhir.
- Mematikan fitur: `clean.auto` `false` atau hapus kunci `clean`. Semua kunci opsional, schema tetap `version` 1, jadi
  tidak ada `config.json.bak-v<n>`.
- Daftar lindung: hapus blok bertanda dari `~/.config/mole/whitelist`, atau kembalikan `whitelist.sidekick-bak`.
  Kalau berkas itu tadinya tidak ada, hapus berkasnya supaya bawaan Mole berlaku lagi.
- App dan CLI: pasang ulang rilis v1.0.1. Tag v1.1.0, dmg, zip, dan SHA256SUMS seperti T21.
- Perubahan di mesin pemilik (memasang Mole lewat Homebrew di worker, mengeluarkan `mole` dari `tools.exclude`,
  menyalakan `clean.auto`) masing-masing menunggu izin pemilik di T30.

### Perkiraan v1.1 (penyusun, belum dikunci)
T22 3 · T23 4 · T24 6 · T25 2 · T26 4 · T28 7 · T29 5 · T30 4 = **±35 jam** kerja maintainer, di luar waktu desainer
(T27). Bagian CLI saja (T23–T26): ±16 jam.

## v1.2 (30-11): tugas T31–T39 (aksi papan dan login web)
Kebutuhan R49–R63 dan AC28–AC42: PRD §24, §26. Gerbang: v1.2 dibangun sesudah v1.1 selesai (T30). T32 ke atas
menunggu tinjauan pemilik atas T31. Butir terbuka PRD Q16–Q24 dan Q26 punya bawaan aman, jadi tidak menahan T33–T35
kalau pemilik mengizinkan mulai dengan bawaan itu; D-9 sampai D-19 (DBD §12) menahan T37 dan T38; TRD T-20 butuh izin
pemilik karena menyentuh akun Mac.

| ID | Tugas | Kebutuhan | Bergantung | Pemilik | Status | Uji / bukti |
|---|---|---|---|---|---|---|
| T31 | Revisi enam dokumen ke v1.2 | semua v1.2 | K16, K17 | maintainer | draft 30-11 (dokumen ini), belum ditinjau pemilik | enam dokumen memuat R49–R63 dan AC28–AC42 |
| T32 | Uji kontrak dengan tangan: `comment`, `unblock`, `archive` di papan uji Hermes (T-18, T-22); `dscl` tanpa terminal (T-19); server WEBrick dan cookie lewat `tailscale serve` (T-23); hitungan gagal macOS (T-20) | R50, R55, R60 | T31 ditinjau; izin pemilik untuk papan uji dan T-20 | maintainer | sebagian 01-12: T-18, T-19 lulus di papan uji `sk-uji`; T-20 butuh izin pemilik; T-22, T-23 lewat pakai nyata di T39 | catatan per butir di `03-Infra/Arsip/2026-11-30-sidekick-v1.2-docs/HASIL-T32.md`; papan uji dihapus |
| T33 | Tiruan `hermes` di tes; `board --json` dengan `ask`, `answered`, `actions`, `stale`, `chat`, `hermes`; alasan `triage` dan `waiting-bot`; kunci `board.staleDays` dan `board.bots` serta validasinya | R49, R52, R53, R62, R63 | T30; T31 ditinjau; Q17, Q20 | maintainer | selesai 01-12 | AC28, AC32, AC33 (`stale`), AC39, AC42; AC19 ≤10 dtk; 18 tes |
| T34 | `board answer\|resume\|close`: cek bentuk id, baca ulang DB, argv, batas waktu, kode keluar, `actions.jsonl`; baris `hermes` di `doctor` | R50, R51, R54, R58, R59, R61, R62 | T33; T-18; Q16, Q24, Q26 | maintainer | selesai 01-12 | AC29, AC30, AC31, AC33, AC38; 12 tes + T-18 (T32) |
| T35 | Server web: berkas Ruby, tiruan `dscl`, login, sesi, CSRF, batas percobaan dan pesan Telegram, `/action`, `web_serve` memilih server, kunci `web.login` dan `web.sessionMinutes`, baris `web login` di `doctor` | R55–R58, R60 | T34; T-19, T-23; Q19, Q21, Q22 | maintainer | selesai 01-12 | AC34–AC37, AC41; 18 tes web; T16 tetap lulus; T-23 (tailscale serve di HP) menyusul di T39 |
| T36 | Brief ke desainer dan arah tampilan v1.2 | R49–R57 | T31 | **desainer** | selesai 01-12 | DBD §12 terisi: D-9..D-19 dari desainer |
| T37 | Halaman web: login, Keluar, tombol di kartu, form Jawab, daftar kartu basi, dua bahasa, draf tidak hilang saat segar | R49–R57 | T33, T35, T36 | maintainer | selesai 01-12 (web), belum review desainer | AC40 (web): uji browser 390 px manual — login/salah/kunci 6×/403 tanpa kolom/sesi; Jawab → `ready` + komentar; Tutup + alasan → `archived`; Kartu basi; tanpa `web.login` = papan v1.0 tanpa tombol. Belum: uji otomatis browser, mockup desainer |
| T38 | App: tombol di kartu, form Jawab, daftar kartu basi, Buka di Telegram, Pengaturan (`board.bots`, `board.staleDays`, `web.login`), VoiceOver dan keyboard, mode demo, selftest | R49–R54 | T33, T34, T36; Q18 | maintainer | selesai 01-12 (app), belum review desainer | AC40 (app) di demo lewat AX: aksi VoiceOver per kartu (Jawab/Lanjut, Buka di Telegram, Tutup…), sheet Jawab (kosong ditolak, 0/2000, ⌘Return, kirim → pesan D-15), strip + Kartu basi, konfirmasi Tutup + alasan → kosong; Pengaturan `board.bots`/`board.staleDays`/`web.login`; tombol A/T/Delete; selftest. Belum: tangkapan layar (TCC rekam layar ditolak di host), Jawab nyata dari app (T39), mockup desainer |
| T39 | Integrasi di mesin pemilik dan rilis v1.2: isi `board.bots`, satu Jawab nyata, `web.login` dan uji dari HP, T-21, README dan INSTALL-AGENT, tag, dmg | semua | T32–T38; izin pemilik per langkah | maintainer | **selesai 01-12**: rilis v1.2.0, app dari rilis terpasang di host | `board.bots` 11 bot, 15/15 kartu ber-`ask` punya `chat`; Jawab dari terminal diambil bot ±1 mnt (T-22); login web dari HP + Jawab diambil bot di menit yang sama (T-23); CI hijau sesudah `cap` (tanpa `/usr/bin/timeout` di macOS <27.2) dan tiruan `sudo`; T-21 dan T-20 belum dicatat |

### Pengujian v1.2
- Tiruan `hermes` = `cli/tests/fake-bin/hermes`, pola `orca`. Tiap panggilan dicatat satu baris per unsur argv ke
  `$FAKE_ROOT/hermes.argv`, supaya AC29 bisa memastikan teks jawaban tiba sebagai satu unsur. `comment`, `unblock`,
  dan `archive` mengubah `kanban.db` fixture di HOME tiruan (`cli/tests/cli.sh:339`); `$FAKE_ROOT/hermes.rc` = kode
  keluar paksa untuk satu subperintah (AC30). Fixture ditambah kolom `payload` di `task_events` dan tabel
  `task_comments`, `task_links`.
- Temuan penyusun: `fake-bin` ada di depan PATH tes (`cli/tests/cli.sh:7`), jadi tiruan menang selama U46 hanya
  menambah folder di belakang PATH. Tes tanpa `hermes` memakai pola `mo`: `SIDEKICK_HERMES_PATHS=""` dan PATH tanpa
  `fake-bin` (`cli/tests/cli.sh:498`).
- Temuan penyusun (dibaca dari kode, belum diuji): CLI `hermes` asli menentukan letak papan dari env
  `HERMES_KANBAN_HOME`, lalu `HERMES_HOME`, baru HOME (`hermes:kanban_db.py:401`–`409`), dan sesi agen di host memasang
  `HERMES_HOME`. HOME tiruan saja tidak melindungi papan asli kalau `hermes` asli sampai terpanggil dari sesi seperti
  itu. Sabuk kedua = patokan TRD §14.3 U46: Sidekick sendiri memasang `HERMES_KANBAN_HOME` = `$HOME/.hermes`, jadi
  dengan HOME tiruan `hermes` asli pun hanya menyentuh papan fixture. Hash DB asli tidak dipakai sebagai cek, karena
  bot di host mengubahnya terus.
- Tiruan `dscl` = `cli/tests/fake-bin/dscl`: membaca sandi dari stdin, membandingkan dengan `$FAKE_ROOT/dscl-pass`,
  keluar 0 atau 10, dan mencatat argv ke `$FAKE_ROOT/dscl.argv` (AC34: sandi tidak ada di argv). Server memanggil
  `dscl` dengan jalur mutlak, jadi `fake-bin` di PATH tidak cukup: tes memasang `SIDEKICK_DSCL`.
- Sabuk kedua untuk akun: tes memakai nama akun karangan lewat `SIDEKICK_WEB_USER`. Kalau `dscl` asli sampai
  terpanggil karena salah pasang, ia mengenai akun yang tidak ada, bukan akun Mac sungguhan. Sandi uji = teks karangan.
- Server diuji dengan `/usr/bin/curl` seperti cek T16 (`cli/tests/cli.sh:455`). Header `Tailscale-User-Login`, cookie,
  dan token CSRF dikirim tangan, karena tes tidak lewat `tailscale serve`. Jam untuk sesi habis dan masa tolak
  dipalsukan dengan env, pola `SIDEKICK_CLOCK` (`cli/sidekick:1172`).
- Uji kontrak Hermes (T32), dijalankan tangan sebelum rilis dan tiap Hermes naik versi, tidak di CI: papan uji buatan
  sendiri (`hermes kanban boards create`), satu tugas diblokir, lalu `comment`, `unblock`, `archive` dengan argv BSD
  §8.5. Papan `default` tidak disentuh.
- Uji browser halaman login butuh HTTPS karena cookie `Secure`: dilakukan lewat `tailscale serve` di mesin pemilik
  (T39). Perilaku browser terhadap cookie itu di `http://127.0.0.1` belum dicek (T-23).
- Tes yang ada: 167 baris cek `t` di `cli/tests/cli.sh` pada `697628b`. Tidak dijalankan untuk T31, karena tidak ada
  kode yang berubah.
- `tools/check-private.sh` wajib exit 0 sebelum setiap push. Username bot dan nama akun Mac adalah data rumah: contoh
  di dokumen dan tes memakai `example_bot` dan `user@example.com`.

### Rilis dan jalan mundur v1.2
- Aksi tidak punya jalan mundur dari Sidekick: komentar menetap di Kanban dan `archive` tidak punya pembatal (TRD
  §14.2 butir 7). Jalan mundur di bawah hanya mencegah aksi berikutnya.
- `[USUL]` U48, urutan pasang di mesin pemilik (T39), tiap langkah menunggu izin pemilik:
  1. `hermes kanban boards export` sebagai catatan keadaan sebelum aksi pertama. Itu bukan pemulih di tempat: `boards
     import` membuat papan baru.
  2. `board --json` saja. Pemilik melihat `ask` dan daftar kartu basi; belum ada yang ditulis.
  3. Satu Jawab dari terminal untuk satu kartu pilihan pemilik, lalu lihat apakah bot mengambilnya (T-22).
  4. App. Lalu `web.login` dan uji dari HP. Kartu basi lain sesudah itu.
- Urutan bangun: T33–T34 (CLI) sudah memberi Jawab dari terminal; T35 dan T37 menambah web, T38 menambah app. Tiap
  modul dipasang di host begitu tesnya lulus (K9a), rilis publik v1.2 sekali di akhir.
- Mematikan login dan aksi web: `web.login` `false` atau hapus kuncinya, lalu `sidekick watch install`, yang memulai
  ulang `watch` (`cli/sidekick:1240`–`1241`); setelan web dibaca sekali saat `watch` mulai (`cli/sidekick:82`).
  Halaman kembali seperti v1.0. Setelan `tailscale serve` tidak berubah di arah mana pun: port dan alamatnya sama.
- Login terkunci: hapus `state/watch/login-fails`. Akun Mac tidak diubah Sidekick, jadi tidak ada yang dipulihkan.
- Semua kunci config baru opsional dan `version` tetap 1, jadi tidak ada `config.json.bak-v<n>`. `actions.jsonl`
  boleh dihapus kapan saja.
- App dan CLI: pasang ulang rilis v1.1. Tag v1.2.0, dmg, zip, dan SHA256SUMS seperti T21.

### Perkiraan v1.2 (penyusun, belum dikunci)
T31 4 · T32 3 · T33 5 · T34 6 · T35 10 · T37 8 · T38 9 · T39 4 = **±49 jam** kerja maintainer, di luar waktu
desainer (T36). Bagian CLI saja (T33–T34): ±11 jam.

## v1.3 (01-12): tugas T40–T58 (kuota model dan worker)
Kebutuhan R64–R88 dan AC43–AC60: PRD §31, §33. Gerbang: menurut wewenang PRD §34, T41 ke atas mulai sesudah ringkasan
T40 dikirim ke pemilik. Pemilik menjawab lima butir pada 01-12 (PRD K20): risiko endpoint tidak resmi diterima,
`maxJobs` 2 dengan antre, sumber `9router` tidak dibangun, pesan Telegram saat sisa kuota di bawah 10%. Lewat K21
pemilik menyetujui usulan untuk dua butir sisanya: batas tunggu 60 menit, dan `claim` tidak antre. Lewat K22:
`claim` juga keluar 1 saat slot kosong menjadi giliran `run`, dan job CI yang jatuh ke host saat worker penuh
diterima sementara lalu diukur dua minggu (T58). Lewat K23 pemilik menyetujui usulan untuk sembilan butir lagi
(PRD Q31, Q33–Q35, Q37–Q41), jadi tidak ada lagi tugas yang menunggu jawaban pemilik atas butir PRD §36; yang
terbuka di sana tinggal Q36 (desainer). Rilis publik tidak lagi menunggu jawaban Q27 (U69 gugur).
Lewat K24 (02-12) pemilik menyetujui U62, U64, U75, dan U76 serta dua pilihan desain. D-20 sampai D-35 dijawab
desainer 02-12 (DBD §14), jadi T46, T47, T51, dan T57 tidak lagi menunggu arah. Sisa yang tidak dijawab brief
pertama dijawab desainer lewat tambahan brief pada hari yang sama (DBD §14); yang masih menahan kata tinggal D-36
(T49, T51) dan dua field yang diminta desainer dari CLI (jumlah inti, jam sukses terakhir pembaca gagal; T49).
Lewat K25 (02-12) pemilik menyetujui usulan tidur worker (R89–R91): tugas baru T59, dan T49 serta T51 diperluas; K25
mengganti bagian K23 tentang tanpa aturan sudo kedua. Kata dan rupanya belum ditanyakan ke desainer (DBD D-36). Uji
T41 sebagian jalan 02-12 (TRD §15.3): T-24 dan T-26 selesai; T-27, T-29, T-30, dan T-31 sebagian; T-25 terganggu
dan diulang. T-25, T-32, dan T-35
butuh pemilik di depan worker (lid, dua job bersamaan, aturan sudo); T-28 butuh kunci dari pemilik; uji tombol suhu
dan tombol pasang aturan butuh pemilik (jendela sandi admin).
Lewat K26 (02-12) pemilik menjawab Q45, yang dibuka T-24: kuota Claude tidak ditampilkan di mesin pemilik. Tidak
ada tugas baru. Ketergantungan T42 pada Q45 gugur; yang tersisa satu langkah pasang: `claude` masuk
`quota.exclude[]` di config kedua Mac (U68 langkah 2). Kunci `quota.claudeConfigDir` sudah dibangun bersama T49
sebagai pilihan maintainer (TRD U80) dan tidak dipakai di mesin pemilik.
Build 02-12 dan 03-12 di cabang `v1.3`, digabung ke `main` 03-12 pada `8c2cbad` (belum dirilis, versi masih 1.2.0,
belum ada tag v1.3.0; dicek penyusun 03-12 09:06 WITA):
T42–T44, T46–T52, T54, T55, T57, dan T59 dibangun dan lulus dengan tiruan menurut laporan build; T41, T53, T56, dan
T58 belum selesai. Review desainer atas build jalan 03-12: sepuluh temuan (B-1 sampai B-10), semuanya diperbaiki
dan lulus cek ulang (DBD §14). Perbaikannya di app dan web (tugas T46, T47, T51, T57); baris tugas itu tidak diubah
untuk itu. Tiga perbaikan dari temuan penyusun pada revisi K26 dibangun 03-12 (`a2bd0dc`, sudah
di `main`): pembacaan `keepAwake` (T49), penanda `app push` (T52), dan cek U65 di kedua pemasang (T51). Rinciannya:
TRD U57 dan §15.7 butir 10 dan 11.
Pilihan maintainer dan selisihnya dengan dokumen: TRD §15.7. Kolom Status T41–T59 di tabel bawah datang dari cabang
lewat penggabungan itu (pada revisi K26 kolom itu sengaja tidak diubah di `main`, supaya tidak bentrok). Pada revisi
K27 penyusun memperbaruinya hanya di tempat keadaannya berubah: T40, T41, T42, T45, T49, T51, T52, T53, T55, T56,
T58, dan T59.
Angka cek lulus di tiap baris = angka saat batch itu selesai, bukan angka sekarang.
Lewat K27 (03-12) pemilik memutuskan cara rilis: v1.3 dirilis sekarang, dengan tidur worker mati secara bawaan.
Syarat rilis dari build (bagian tidur worker tidak dirilis sebelum T-35 butir (a) dan (b) lulus di worker), yang
menurut temuan penyusun pada revisi K26 menahan rilis v1.3 seluruhnya, diganti K27: T-35 tetap terbuka dan menjadi
syarat sebelum bawaan itu dinyalakan di rilis berikutnya. Tidak ada tugas baru: bawaan mati dibangun 03-12
(`72e3c5a`) dan dicatat di T51, T53, dan T59.
Temuan penyusun: baris Bergantung T53 memuat T41 dan T56, yang belum selesai, sedangkan K27 hanya menyebut T-35.
Dibaca penyusun, bukan kata pemilik: tag tidak menunggu sisa T41 (T-25, T-27 sampai T-31) dan T56 (T-32); sisa itu
tetap dikerjakan lewat urutan U68 sesudah rilis. Kalau bacaan itu keliru, yang menahan tag adalah daftar itu.
Keadaan T53 saat revisi K27 ditulis (dibaca penyusun 03-12 09:06 WITA, tanpa mengubah): `72e3c5a` belum ada di
`main`, jadi kode di `main` masih berbawaan menyala; versi CLI masih 1.2.0; belum ada tag. Di host pemilik: config
memuat `workers[].maxJobs` 1 dan `queue.waitMinutes` 0 (U68 langkah 1, bagian config) serta `claude` di
`quota.exclude[]` (U68 langkah 2, bagian host); CLI yang terpasang menunjuk ke berkas CLI di pohon kerja repo ini,
jadi yang dibaca sudah kode v1.3 sejak penggabungan; app host masih bundel 1.2.0. Worker tidak dibaca.
Temuan penyusun atas keadaan itu: CLI v1.3 dengan app v1.2 adalah pasangan yang menurut BSD §9.1 tidak boleh
terpisah. Selama app host belum diganti, menyimpan Pengaturan dari app itu menghapus `workers[].maxJobs` (dibaca
penyusun di kode app v1.2.0: kunci `workers` ditulis ulang seluruhnya tanpa field itu), dan CLI lalu memakai bawaan
2: dua job bersamaan di worker sebelum T-32 dan di luar urutan U68 langkah 7. `queue.waitMinutes` dan `quota` tidak
ikut hilang. Sampai app v1.3 terpasang di host: jangan menyimpan Pengaturan dari app; kalau terlanjur, pasang lagi
`workers[].maxJobs` 1 lewat `config set`.

| ID | Tugas | Kebutuhan | Bergantung | Pemilik | Status | Uji / bukti |
|---|---|---|---|---|---|---|
| T40 | Revisi enam dokumen ke v1.3 | semua v1.3 | K18–K27 | maintainer | draft 01-12 (dokumen ini), direvisi sesudah K20, K21, K22, K23, K24, K25, K26, dan K27; usulan yang tidak ditanyakan belum ditinjau pemilik | enam dokumen memuat R64–R91 dan AC43–AC63 |
| T41 | Uji kontrak dengan tangan: Claude sukses (T-24), Keychain (T-27), OpenRouter (T-28), Codex kedaluwarsa (T-30); di worker: lid (T-25), FileVault sesudah restart (T-26), salin bundel (T-29), aturan tidur worker (T-35); `pmset -g therm` (T-31) | R65–R67, R76, R77, R81, R89–R91 | T40; pemilik untuk T-25, T-28, T-35, dan sisa T-27 | maintainer | sebagian; 03-12: T-32 selesai dan T-35 sebagian (TRD §15.8). Keadaan 02-12: T-24 dan T-26 selesai; T-27, T-29, T-30, dan T-31 sebagian; T-25 terganggu dan diulang; T-28 dan T-35 belum. T-35 tidak lagi menahan rilis v1.3 (K27) dan tetap terbuka: syarat sebelum bawaan tidur worker dinyalakan. T-33 (baca skrip CI pemanggil `claim`) selesai 01-12. Hasil di TRD §15.3 | catatan per butir di luar repo: nama dan tipe field saja, tanpa nilai id |
| T42 | Tiruan provider dan Keychain di tes; `quota [--json]` dengan adaptor `codex` dan `claude`; keadaan `login`, `permit`, `error`; cache dan interval; daftar izin field; kunci `quota.*` dan validasinya | R64–R66, R69, R71–R73, R83 | T40; Q45 dijawab pemilik (K26) | maintainer | selesai 02-12 (CLI): 28 cek baru di `cli/tests/cli.sh`, 281 lulus; tiruan `curl` menjawab `SIDEKICK_QUOTA_API_*` dan mencatat metode, jalur, nama header; tiruan `security` membaca `-s -a -w` menurut nama dan mencatat tiap panggilan; config dasar tes dipatok `quota.auto` false. `claude` hanya memetakan `five_hour`, `seven_day`, `seven_day_<model>`, `expiresAt` dibaca sebagai milidetik (dipastikan T-24, 02-12) | AC43–AC48 |
| T43 | Adaptor `openrouter` dan `quota set openrouter` (masuk v1.3, K23) | R67 | T42; T-28 | maintainer | selesai 02-12 (CLI): 6 cek baru, 287 lulus; kunci dari stdin, diuji ke provider sebelum disimpan, Keychain `io.github.sidekick` akun `openrouter-api-key`; saldo dari `data.limit_remaining` menurut dokumen publik OpenRouter, belum dilihat dengan kunci sungguhan (T-28) | AC45 dengan tiga sumber; kunci uji tidak ada di argv (pola AC10) |
| T44 | Pengumpulan: `~/.sidekick/quota.json` di worker, pengambilan lewat ssh, `machines[]`, `watch` mengisi `board.json.quota`, salinan publik tanpa `quota` | R70, R84 | T42 | maintainer | selesai 02-12 (CLI): 10 cek baru, 297 lulus; worker menulis `~/.sidekick/quota.json` (`{ts, sources}`, mode 600), host mengambilnya dengan satu `ssh cat` per worker per interval; `off` = isian terakhir, `none` = belum ada berkas; `watch` melepas `quota` ke latar tiap `quota.minutes` (`state/watch/quota-at`) dan menyalin `state/quota.json` ke `board.json.quota`; salinan publik tanpa `quota` | AC49, AC50 (bagian berkas); AC19 tetap ≤10 dtk |
| T45 | Brief ke desainer dan arah tampilan v1.3 | R79, R80, R84, R87, R88 | T40 | **desainer** | selesai 02-12: brief dan mockup v1.3 di luar repo; sisa TERBUKA didaftar di DBD §14; review atas build 03-12: sepuluh temuan (B-1 sampai B-10), semuanya lulus cek ulang | DBD §14 terisi (D-20 sampai D-35) |
| T46 | App: kuota di host dan di worker (pembacaan berkala di worker, tombol izin Keychain), Pengaturan `quota.*`, dua bahasa, mode demo, selftest | R84 | T42, T44, T45; T-27 untuk tombol izin Keychain | maintainer | selesai 02-12: butir sidebar Kuota (host sesudah Papan, worker sesudah Ringkasan; angka = sumber bermasalah), per mesin host dulu, sisa n% + batang 6 pt + reset dua baris, lipat login sama (C-4, hanya bila angka & reset identik), keadaan hampir habis/habis/perlu login/perlu izin/gagal/data lama/membaca + kosong/mati, VoiceOver satu elemen per sumber; worker baca `quota --json` tiap `quota.minutes`, tombol Izinkan Keychain → `quota --json --keychain` hanya atas klik; Ringkasan baris masalah (D-26); Pengaturan Kuota model (`quota.keychain` dipertahankan); selftest + demo `v13`; T-27 belum diuji di Keychain asli | AC50 (app); kuota tidak ada di ikon menu bar (K23); review desainer |
| T47 | Halaman web: kuota untuk sesi yang masuk | R84 | T44, T45 | maintainer | selesai 02-12: Kuota model di bawah antrean, di atas Pemakaian 9router, hanya bila `auth` dan board.json membawa `.quota` (salinan publik tanpa kuota, server 401 tanpa sesi); host tampil penuh, sumber bermasalah penuh, ok/data lama dilipat "…semua di atas n%" (n dari `quota.lowPct`); reset 7 hari tanpa hitung mundur; tanpa login satu kalimat Q41; `#working` membuka tab Kerja (tautan review); tangkapan `app/tools/capture-web-v13.sh` (Chrome headless, 500 px) | AC50 (web); T16 dan AC41 tetap lulus |
| T48 | Batas job: slot kunci, `workers[].maxJobs` bawaan 2 (K20), kandidat diurutkan menurut slot terisi, `claim --exclusive` untuk `clean` dan `parity`, `maxJobs` dan `running` di `status` | R78 | T40 | maintainer | selesai 02-12 (CLI): 13 cek baru di `cli/tests/cli.sh`, 224 lulus; config dasar tes dipatok `maxJobs` 1 | AC52; AC13, AC23, dan cek kunci yang ada tetap lulus |
| T49 | Kesehatan: pembaca di worker, `health [--json]`, `state/health/`, ambang dan Telegram, alasan `locked`, `health updates`, suhu lewat skrip atau `pmset`. Sesudah K25: butir `sleepDisabled` dan `sleepAuto`, pesan tidur dimatikan di luar Sidekick, dan pesan pelepasan karena baterai dari `awake.reason` | R74–R76, R79, R82, R90 | T40; T-26, T-31; T59 untuk `awake.json`; T-35 untuk bentuk `SleepDisabled` | maintainer | selesai 02-12 (CLI), audit 02-12: 30 cek baru + 3 cek audit di `cli/tests/cli.sh` (35 dengan T50); satu ssh per worker, `state/health/<worker>.json` + `at`; `warn[]` disk/thermal/battery/autoUpdate/rebooted + `sleepDisabled` (T-25, hanya peringatan); `locked` = pernah menjawab ssh lalu ditolak (T-26), ping bukan syarat `on`; `pmset -g therm` normal = hanya baris "No … recorded" (T-31); `health updates` hanya `softwareupdate -l`; `quota.claudeConfigDir` (T-24) memakai butir Keychain berakhiran sha256(path)[:8]; bagian K25 selesai 02-12 (batch E): `sleepDisabled` + `sleepAuto` (awake.json <10 mnt, `on`), Telegram butir itu hanya saat `sleepAuto` false, pesan pelepasan baterai dari `awake.reason` di siklus status dengan kunci `health:battery` (satu kejadian = satu pesan); perbaikan 03-12 (`a2bd0dc`): `keepAwake` hanya menghitung opsi `caffeinate` sendiri, dan `sleepAuto` juga true saat `reason` `push`, 3 cek baru; syarat rilis T-35 diganti K27 (dirilis, mati secara bawaan) | AC51, AC53, AC62 (bagian host); AC19 tetap ≤10 dtk |
| T50 | `stats [--json]` dari `jobs.jsonl` | R80 | T40 | maintainer | selesai 02-12 (CLI): 5 cek baru di `cli/tests/cli.sh` (340 → 345 lulus); per worker: job, berhasil, gagal, jumlah `durationMs`, job terlama, jam per hari; `since` = job tertua di berkas (mesin apa pun, perbaikan audit); job host dan job tanpa baris selesai tidak dihitung; label "durasi job di worker", kata dihemat tidak dipakai (Q39) | AC54 |
| T51 | App: kartu kesehatan dan statistik di host; di worker `worker.keepAwake` dan tombol Aktifkan pembacaan suhu; `maxJobs` di Pengaturan; Periksa update. Sesudah K25, di app worker: setelan tidur worker, tombol pasang aturan (jendela sandi admin), panggilan `awake` tiap siklus, dan kait keluar yang memanggil `awake off`; di kartu host: butir tidur dimatikan | R75, R77, R79, R80, R82, R89–R91 | T45, T48–T50, T59; T-25; T-35; DBD D-36 untuk kata dan rupa | maintainer | selesai 02-12 (uji tombol suhu dan T-25 menunggu pemilik): butir sidebar Worker (host), kartu per worker urut B1 (terkunci, putus, gagal, ada butir, sehat, belum dibaca, dimatikan) dengan kepala simbol + kata, FixLine per butir `warn[]` (kata C-1, tanpa jam mulai), kisi 10 sel (lewat ambang `warn`, data lama `text2`), Terjaga menurut B2, Periksa update (`health updates`, daftar saja + tombol Buka Pengaturan Sistem = Berbagi Layar ke worker), mati dengan alasan teks saat worker sibuk/terkunci/putus/dimatikan; statistik `stats --json` (Durasi job di worker, 8 hari); Ringkasan baris worker bermasalah; Pengaturan host Job sekaligus 1–8; app worker: Tetap bangun saat dicolok (`caffeinate -s -w <pid app>`), Aktifkan pembacaan suhu (dialog admin macOS, aturan sudoers dicek `visudo -c` sebelum dipasang), Izinkan Keychain; `cores` (C-5) dipakai bila CLI membawanya; bagian K25 selesai 02-12 (batch E, nama kerja K25 sampai D-36): app worker Tahan tetap bangun saat jadi worker Otomatis/Mati, teks belum bekerja + tombol Pasang aturan tidur (dialog admin, pola tetap dicek root, `visudo -cf` di folder root, uji `sudo -n`, gagal = berkas dihapus), `awake` tiap siklus, `awake off` di kait keluar dan saat setelan dipindah ke mati; kartu host: butir tidur oleh Sidekick / di luar Sidekick; 03-12: cek U65 di kedua pemasang (`a2bd0dc`: jalur bukan milik root atau bisa ditulis selain root → exit 5, tidak ada yang dipasang) dan bawaan setelan tidur worker mati (`72e3c5a`, K27; app hanya menulis kunci itu saat `true`); syarat rilis T-35 diganti K27 | AC51 (tampilan), AC53, AC63 (bagian tangan); review desainer; uji tombol suhu dan tombol pasang aturan oleh pemilik |
| T52 | `app push <worker>` dan tanda versi berbeda | R81 | T49; T-29 | maintainer | selesai 02-12 (batch E; memulai ulang app di sesi layar worker menunggu uji T-29): rsync ke `Sidekick.app.new`, lalu `Sidekick.app` → `Sidekick.app.old`, baru dipindah; semua slot diambil `claim --exclusive` selama salin (pola `clean`); app yang sedang jalan ditutup dengan perintah quit AppleScript lalu dibuka lagi; versi dibaca ulang lewat `health`; kartu S16: Perbarui app ke <versi>… hanya saat versi berbeda, konfirmasi dengan Batal sebagai bawaan. Ikut di sini: `health settings <worker>` membuka panel Software Update lewat ssh (T-29), mengganti jalan pintas vnc:// di tombol Buka Pengaturan Sistem; 12 cek baru; perbaikan 03-12 (`a2bd0dc`): penanda `~/.sidekick/push` supaya penutupan itu tidak melepas `disablesleep`, app yang tidak kembali dalam 10 dtk → `awake off`, 3 cek baru | bundel di worker tiruan berganti dan bundel lama tersimpan; worker terkunci → exit 4 |
| T53 | Integrasi di mesin pemilik dan rilis v1.3: urutan U68; README, README bahasa Indonesia, `cli/README.md`, dan INSTALL-AGENT (janji jatuh ke host saat sibuk diganti antre); tag, dmg, app di host dan worker | semua | T41–T52, T54–T57, T59; izin pemilik per langkah yang mengubah worker | maintainer | selesai 03-12: v1.3.0 bertag pada `e43caa5`, lalu 1.3.1 dan 1.3.2 (bagian Susulan v1.3 di bawah). Keadaan saat revisi K27: berjalan (03-12, sesudah K27 "rilis sekarang"): dokumentasi pengguna ada (`8bfe413`; bawaan tidur worker mati di `72e3c5a`); cabang digabung ke `main` (`8c2cbad`); di host config U68 langkah 1 dan langkah 2 terpasang. Belum saat revisi K27 ditulis: `72e3c5a` di `main`, nomor versi 1.3.0, tag, dmg, app v1.3 di host dan worker, langkah 2 di worker, dan langkah 3–8 | G14–G19 di kedua Mac; angka kuota sama dengan yang ditampilkan CLI masing-masing |
| T54 | Antre di CLI untuk `run`: tiket `state/queue/`, aturan giliran, batas tunggu dan status `expired`, worker hilang selagi antre, `queue[]` dan `waiting` di `status` dan `board.json`, `queuedAt` dan `waitMs`, `queue.waitMinutes`, teks `usage` dan deskripsi alat MCP `run`. `claim` bawaan tidak antre dan keluar 1 juga saat slot kosong menjadi giliran `run` (K21, K22); `claim --wait` sebagai pilihan; catatan penolakan `claim` di `state/claim-busy.log` (U75, K24) | R85, R86 | T48 | maintainer | selesai 02-12 (CLI): 29 cek baru di `cli/tests/cli.sh`, 253 lulus; config dasar tes dipatok `queue.waitMinutes` 0 | AC55–AC58; AC19 tetap ≤10 dtk |
| T55 | Pesan Telegram kuota hampir habis: `quota.lowPct`, `state/watch/quota-low`, gabung dua mesin berakun sama | R88 | T44 | maintainer | selesai 02-12 (CLI): 13 cek baru, 310 lulus; kelas `fail` lewat kotak keluar; teks EN dan ID dari brief D-31 (termasuk gabungan dua mesin dan sisa berbeda per mesin); skala `utilization` Claude 0–100 (dipastikan T-24, 02-12) | AC60; AC11 tetap lulus (tidak ada pesan ganda) |
| T56 | Ukur di worker pemilik: dua job bersamaan, satu job CI dan satu `run` (T-32) | R78 | T48; pemilik di depan worker | maintainer | selesai 03-12 (T-32, TRD §15.8): yang dijalankan dua `run` dari satu folder, bukan satu job CI dan satu `run`; menemukan folder kerja yang dipakai bersama, diperbaiki di 1.3.1 dan diuji ulang | catatan di luar repo: beban, memori bebas, tekanan suhu, lama tiap job |
| T57 | App dan web: antrean (S18), baris worker dengan n dari `maxJobs` dan jumlah menunggu, hasil kedaluwarsa di Riwayat, `queue.waitMinutes` di Pengaturan, dua bahasa, mode demo, selftest | R87 | T45, T54 | maintainer | selesai 02-12 (app + web): Ringkasan Berjalan n · maks per worker lalu Menunggu giliran (#, label, perintah, worker, sejak, lama; batas dari `queue.waitMinutes`), baris worker n dari maxJobs · penuh · n menunggu, terkunci = Tidak menerima job; menu n berjalan · m di antrean (ikon tetap job berjalan); Riwayat Kedaluwarsa `warn` + kolom Antre, ikut hitungan gagal (brief B4); kartu Macet Kedaluwarsa `warn`; Pengaturan Antrean (0 = Tanpa antre); web tab Kerja daftar antre + baris mesin; board.json menambah `waitMinutes` dan `workers[].reason` (1 cek baru); selftest app; tangkapan `-snapshot` mode demo `v13` | AC59; T16 dan AC41 tetap lulus; review desainer |
| T58 | Ukur dua minggu di mesin pemilik: bagian job `claim` yang jatuh ke host karena worker penuh (T-34, K22) | R78, R85 | T53 (U68 langkah 7); sumber angka: `state/claim-busy.log` (U75, K24) | maintainer | berjalan sejak 03-12 23:43; bacaan dua minggunya 17-12 | catatan di luar repo: `claim` diterima, ditolak, dan persennya per minggu; di atas 10% → ringkasan dan dua opsi K22 ke pemilik |
| T59 | Tidur worker di CLI (U77, K25): `awake`, `awake off`, `awake rule`; kunci `worker.disableSleep` dan validasinya; host menulis `switch.json` ke worker di siklus status dan saat `switch off`; `awake.json` dan field `awake` di `status --json`; batas 10 menit dan pengaman baterai | R89–R91 | T40; T-35 sebelum bawaan dinyalakan (K27) | maintainer | selesai 02-12 (batch E, CLI): 26 cek baru di `cli/tests/cli.sh`, tiruan `sudo` menjalankan dua argv R91 hanya saat berkas aturan tiruan ada; baris `SleepDisabled` yang tidak ada dibaca 0 sampai T-35 (a); 03-12 (`72e3c5a`, K27): kunci `worker.disableSleep` yang tidak ada dibaca `false`, 1 cek baru (nol panggilan sudo dengan aturan tiruan terpasang dan saklar menyala); syarat rilis T-35 diganti K27 | AC61, AC62 (bagian worker), AC63 (bagian baris aturan); AC19 tetap ≤10 dtk; tes tidak memanggil `pmset` atau `sudo` asli |

T54–T57 ditambahkan sesudah K20, T58 sesudah K22, dan T59 sesudah K25; K26 dan K27 tidak menambah tugas. T53 tetap tugas terakhir sebelum rilis, T58 jalan sesudahnya.

### Pengujian v1.3
- Temuan penyusun: `cli/tests/fake-bin/curl` ada di depan PATH tes (`cli/tests/cli.sh:7`) dan hanya mengenal
  Telegram (`cli/tests/fake-bin/curl:2`–`3`); adaptor kuota yang memanggil `curl -K -` akan jatuh ke tiruan itu. Jadi
  tiruan provider = tiruan `curl` yang sama, diperluas: alamat yang cocok dengan `SIDEKICK_QUOTA_API_<SUMBER>` dijawab
  dari `$FAKE_ROOT/quota/<sumber>.json` dengan kode dari `<sumber>.code`, dan tiap permintaan dicatat (metode, jalur,
  nama header tanpa nilainya) ke `$FAKE_ROOT/quota/requests`. Dari catatan itu AC47 (hanya GET) dan AC48 (satu
  permintaan per interval) dicek; argv `curl` sudah dicatat (`cli/tests/fake-bin/curl:4`), jadi AC46 memakai pola cek
  token yang ada (`cli/tests/cli.sh:338`). Server lokal tidak dipakai: semua yang dicek AC46–AC48 sudah tercatat
  oleh tiruan `curl`, dan tes yang ada tidak punya server tiruan untuk provider.
- Temuan penyusun: tiruan Keychain `cli/tests/fake-bin/security` membaca argumen menurut urutan, layanan di `$3`
  dan akun di `$5` (`cli/tests/fake-bin/security:6`). Butir Claude Code dibaca tanpa akun, jadi tiruan itu perlu
  membaca menurut nama pilihan (`-s`, `-a`, `-w`) dan mencatat tiap panggilan. Dari catatan itu dicek: keadaan
  `permit` tidak meminta isi butir (AC44), dan tidak ada perintah tulis ke butir milik alat lain (AC47).
- Sabuk kedua untuk login sungguhan: semua tes kuota jalan dengan HOME tiruan (pola `sk2`, `cli/tests/cli.sh:204`),
  jadi `~/.codex` dan `~/.claude` asli tidak terbaca; `SIDEKICK_QUOTA_API_*` selalu dipasang ke alamat karangan,
  jadi kalau `curl` asli sampai terpanggil karena salah pasang, yang dihubungi bukan provider. Token uji = teks
  karangan; satu cek memastikan teks itu tidak ada di bawah folder state, di log, dan di `board.json`.
- Fixture jawaban provider dikarang di dalam skrip tes dari nama field BSD §9.2. Salinan spike tidak disalin ke
  repo: isinya memuat email dan id akun.
- Jam untuk kedaluwarsa token, interval, dan `retryAt` dipalsukan dengan `SIDEKICK_CLOCK` (`cli/sidekick:1293`).
- Worker tiruan = `cli/tests/fake-bin/ssh`, yang menjalankan perintah dengan HOME = folder worker itu
  (`cli/tests/fake-bin/ssh:11`): berkas hasil kuota dan pembaca kesehatan diuji di sana. `pmset`, `fdesetup`,
  `defaults`, `sw_vers`, dan `softwareupdate` ditiru sebagai fungsi yang diekspor (pola `sysctl`,
  `cli/tests/cli.sh:620`). Tiruan `softwareupdate` mencatat argv-nya: AC51 lulus hanya kalau satu-satunya argv
  yang tercatat `-l` (K23).
- Temuan penyusun: tiruan `sudo` selalu keluar 1 (`cli/tests/fake-bin/sudo:3`), dan tes `clean` bergantung pada itu
  (`cli/sidekick:645`). Untuk AC53 tiruan itu mencatat argv dan hanya berhasil untuk jalur `SIDEKICK_SUHU` saat
  berkas penanda ada; `sudo -n true` tetap gagal.
- Tidur worker (AC61–AC63, T59). Tes tidak pernah mengubah daya mesin yang menjalankannya: `pmset` ditiru sebagai
  fungsi yang diekspor (sudah di daftar di atas) dan tiruan `sudo` tidak pernah meneruskan ke biner asli. Tiruan
  `pmset` membaca dan menulis nilai `SleepDisabled` serta keadaan baterai dari berkas di folder worker tiruan, jadi
  `-g`, `-g batt`, dan `-a disablesleep <n>` saling konsisten. Tiruan `sudo` menerima tepat dua argv R91 saat berkas
  penanda aturan ada dan mencatat tiap argv; selain itu keluar 1. `SIDEKICK_AWAKE_RULE` menunjuk berkas aturan
  tiruan. Umur `switch.json` dimundurkan dengan `touch -t` (pola `cli/tests/cli.sh:307`). Yang dicek dari catatan
  argv: jumlah panggilan (satu saat berubah, nol saat sama), tidak ada argv di luar dua itu, dan nol panggilan
  dengan setelan mati. Bentuk `SleepDisabled` di tiruan mengikuti keluaran host (TRD temuan 29); bentuk saat 0
  diperbarui sesudah T-35. Baris `awake rule` diperiksa `/usr/sbin/visudo -cf` asli terhadap berkas sementara; itu
  hanya membaca.
- Uji kontrak provider (T41), dijalankan tangan sebelum rilis dan saat ada laporan angka janggal, tidak di CI: satu
  GET per sumber dengan login sungguhan di mesin pemilik; yang dicatat nama dan tipe field, dibandingkan dengan
  pemetaan BSD §9.2. Tidak di CI karena butuh login sungguhan dan memanggil provider.
- Tidak bisa ditiru dan diuji tangan di worker: lid tertutup (T-25), restart dengan FileVault (T-26), dialog
  Keychain (T-27), jendela sandi admin untuk tombol suhu dan tombol pasang aturan tidur worker, perilaku `sudo`
  dan `pmset` asli dengan aturan R91 serta kait keluar app (T-35), dan dua job sungguhan bersamaan (T-32).
- Temuan penyusun: config dasar tes tidak memuat `maxJobs` (`cli/tests/cli.sh:11`–`15`), dan tiga cek menguji
  perilaku yang diubah K20 (TRD §15.2 butir 23). Config dasar itu diberi `workers[].maxJobs` 1 dan
  `queue.waitMinutes` 0, sehingga cek yang ada menjadi uji kompatibilitas v1.2 tanpa diubah (AC58); bawaan baru
  diuji di bagian tersendiri dengan config tanpa kedua kunci itu.
- Antre (AC55–AC58): pemegang slot = proses `sleep` yang di-`claim` (pola `cli/tests/cli.sh:149`–`151`); penunggu
  dijalankan di latar dan ditunggu lewat isi `state/queue/`, bukan jeda tetap (pola `locks`, `cli/tests/cli.sh:74`).
  `SIDEKICK_QUEUE_POLL` memendekkan jeda cek. Urutan giliran diuji dengan dua penunggu yang masuk berselang lebih
  dari satu detik, karena nama tiket berresolusi satu detik. Worker hilang selagi antre: berkas `<nama>.down` tiruan
  ssh (`cli/tests/fake-bin/ssh:8`) dan `switch off`. Batas tunggu: umur antre dihitung dari jam masuk di tiket, jadi
  tes memundurkan jam itu (pola memundurkan berkas kotak keluar, `cli/tests/cli.sh:307`). `claim` (AC56): dua
  `claim` memegang kedua slot, yang ketiga keluar 1, `state/queue/` tetap kosong, dan `state/claim-busy.log`
  bertambah satu baris beralasan `full` (U75, K24); `claim --wait` diuji seperti
  penunggu `run`. Giliran (K22): satu `run` antre dengan jeda cek dipanjangkan, satu slot dilepas, lalu `claim`
  keluar 1 selagi slot itu kosong dan tiketnya masih ada; barisnya beralasan `turn`.
- Tertahan (AC51, U64): tiruan ssh mendapat berkas `<nama>.locked`, yang menolak dengan `Permission denied` (pola
  `<nama>.down`, `cli/tests/fake-bin/ssh:8`), dan `ping` ditiru sebagai fungsi yang diekspor. Di build `ping` tidak
  dipakai untuk `locked` (TRD §15.7 butir 7): yang diuji worker yang ditolak tanpa pernah menjawab (tak
  terjangkau), worker yang ditolak sesudah pernah menjawab (`locked`), dan worker terkunci yang jalur VPN-nya mati. Peringatan suhu tanpa
  pembaca (AC53, U76): `pmset` tiruan mencetak peringatan karangan; bentuk aslinya belum terlihat (T-31).
- Pesan kuota (AC60): fixture provider dengan satu jendela terpakai 91, lalu `watch --once` berturut-turut; jumlah
  pesan dibaca dari Telegram tiruan (`cli/tests/cli.sh:262`). Lewat reset: `SIDEKICK_CLOCK` digeser melewati
  `resetAt`. Isi pesan dicek tidak memuat token uji.
- Tes yang ada: 206 baris berawalan `t "` di `cli/tests/cli.sh` pada `8967875`. Tidak dijalankan untuk T40, karena
  tidak ada kode yang berubah. Di cabang `v1.3` pada `3e327f2`: 369 baris seperti itu (dihitung penyusun), dan
  laporan build menyebut 386 cek lulus; tidak dijalankan penyusun. Di `main` pada `8c2cbad` (memuat `a2bd0dc`): 374
  baris, dan keluaran tes batch itu memuat 392 baris lulus tanpa baris gagal (dihitung penyusun dari berkas
  keluaran di luar repo); pada `72e3c5a`: 375 baris, laporannya menyebut semua tes lulus tanpa angka. Keduanya
  tidak dijalankan penyusun. `quota.claudeConfigDir` (TRD U80) punya tiga
  cek: berkas di folder yang ditunjuk terbaca, butir Keychain berakhiran hash terbaca sesudah izin, dan jalur yang
  bukan mutlak ditolak `config set`. `health settings` dan `app push` diuji dengan tiruan `open`, `osascript`,
  `pgrep`, dan `rsync`; tempat app di worker tiruan = folder di bawah HOME worker itu (`SIDEKICK_APP`,
  `SIDEKICK_APP_REMOTE`, hanya untuk tes).
- `tools/check-private.sh` wajib exit 0 sebelum setiap push. Email, id akun, dan nama paket milik pemilik adalah
  data rumah: contoh di dokumen dan tes memakai nilai karangan.

### Rilis dan jalan mundur v1.3
- Kuota hanya membaca, jadi tidak ada yang perlu dipulihkan di CLI lain (AC47). Mematikan: `quota.auto` `false`, atau
  satu sumber lewat `quota.exclude[]`. `state/quota.json` dan `~/.sidekick/quota.json` boleh dihapus kapan saja.
  `quota.claudeConfigDir` (TRD U80): menghapus kunci itu = kembali membaca tempat bawaan; Sidekick tidak menulis
  apa pun ke folder yang ditunjuk. Login OAuth terpisah yang dibuat pemilik untuk uji T-24 tidak dipakai Sidekick
  (K26); menghapusnya urusan pemilik lewat CLI-nya sendiri.
- Izin Keychain: `quota.keychain` `false` menghentikan pembacaan. Izin yang sudah diberikan macOS menetap di butir
  itu sampai pengguna mencabutnya sendiri; caranya tidak dicek di sesi ini (T-27).
- Batas job dan antre: `workers[].maxJobs` 1 dan `queue.waitMinutes` 0 di config host = perilaku v1.2 seutuhnya,
  tanpa memasang ulang. Menghapus kedua kunci itu = bawaan K20 (2, antre). Slot dan tiket milik pid mati dibersihkan
  seperti kunci yang ada (`cli/sidekick:158`–`163`). Job yang sedang antre saat mundur: hentikan pemanggilnya, atau
  biarkan sampai mendapat slot.
- Pesan kuota: `quota.lowPct` 0. `state/watch/quota-low` boleh dihapus; akibatnya jendela yang masih di bawah ambang
  diberitahukan sekali lagi.
- Terjaga: `worker.keepAwake` `false`, atau tutup app di worker. Cara ini tidak mengubah setelan daya.
- Tidur worker (K25; mati secara bawaan sejak K27; menyala lagi sejak 1.3.1, lihat Susulan v1.3 di bawah): setelan mati di app worker = `disablesleep 0` sekali, lalu
  Sidekick tidak menyentuhnya lagi. Di config: kunci `worker.disableSleep` tidak ada atau `false`; app menghapus
  kunci itu saat setelan dipindah ke mati. Mencabut aturan: `sudo rm /etc/sudoers.d/sidekick-awake` di worker; kalau
  nilainya masih 1 sesudah itu, `sudo pmset -a disablesleep 0`. Mencopot app tidak menghapus aturan dan tidak
  mengembalikan nilai: tutup app lewat menu dulu. `~/.sidekick/switch.json` dan `awake.json` boleh dihapus kapan
  saja. Worker v1.3 dengan host v1.2: keadaan saklar tidak pernah datang, jadi nilainya tetap 0.
  Di worker pemilik nilai itu sudah 1 sebelum fitur ini ada (TRD T-25). Sesudah aturan dipasang dengan setelan
  otomatis, Sidekick mengembalikannya ke 0 tiap kali saklar mati. Kembali ke keadaan sebelum v1.3 = setelan mati,
  lalu `sudo pmset -a disablesleep 1` dengan tangan.
- Pembaca suhu: `sudo rm /usr/local/sbin/sidekick-suhu /etc/sudoers.d/sidekick-suhu` (RENCANA). Sesudah itu Sidekick
  kembali memakai tanda perlambatan macOS.
- `app push`: bundel lama disimpan di samping yang baru sebagai `Sidekick.app.old`; mundur di worker = hapus
  `Sidekick.app` lalu kembalikan `Sidekick.app.old` ke nama itu, dan buka app-nya. Hanya satu generasi yang
  tersimpan: `app push` kedua menimpa `Sidekick.app.old`, jadi mundur dua langkah = pasang ulang dari dmg rilis.
  `app push` juga menutup dan membuka lagi app worker yang sedang jalan (TRD U57); itu belum diuji di worker (T-29).
  Sejak 03-12 penutupan itu tidak melepas `disablesleep` (penanda `~/.sidekick/push`, BSD §9.6). Penanda yang
  tertinggal lebih tua dari 2 menit tidak dibaca lagi dan boleh dihapus.
- App dan CLI v1.3 dipasang bersama di host dan worker: alasan `locked` dan kunci `workers[].maxJobs` tidak dikenal
  app v1.2 (BSD §9.1, §9.3), dan app v1.2 tidak menampilkan antrean serta menulis job kedaluwarsa sebagai gagal
  (BSD §9.6). Mundur = pasang ulang rilis v1.2.0 di kedua Mac; CLI v1.2 mengabaikan kunci config yang tidak ia kenal
  (`cli/sidekick:84`–`103` hanya memeriksa kunci yang ia tahu) dan tidak membaca `state/queue/` maupun slot
  `state/lock/<nama>.<k>`, jadi sebelum mundur antrean dan slot kedua harus kosong.
- `[USUL]` U68, urutan pasang di mesin pemilik (T53), satu perubahan per langkah. Job CI tidak ikut antre (PRD
  K21), jadi antre tidak lagi menunggu apa pun dari sisi CI. Yang masih ditahan hanya `maxJobs` 2: dua job
  bersamaan belum pernah terjadi di worker ini (T-32).
  1. Sebelum memasang, config host diberi `workers[].maxJobs` 1 dan `queue.waitMinutes` 0; lalu CLI dan app v1.3
     dipasang saat CI kosong. Perilaku job sama dengan v1.2.
  2. Sumber `claude` dimatikan di kedua Mac (PRD K26): `claude` masuk `quota.exclude[]` di config host, lalu di
     config worker lewat `config set` di worker itu (app worker tidak punya isian kuota). Mengubah config worker =
     izin pemilik untuk langkah itu. Lalu `quota --json` dari terminal di host, dibandingkan dengan angka yang
     ditampilkan CLI masing-masing; lalu hal yang sama di worker. Yang diharapkan: `claude` tidak ada di
     `sources[]` kedua mesin. Mundur: hapus nama itu dari `quota.exclude[]`.
  3. `watch`, app, web, dan pesan kuota.
  4. `health` dan `stats`, keduanya baca-saja. Pembacaan pertama di worker pemilik akan melapor tidur dimatikan di
     luar Sidekick dan mengirim satu pesan: nilainya memang sudah 1 (TRD T-25). Catatan maintainer di luar repo
     menyebut nilai itu sedang 0 dan akan dipasang 1 lagi; worker tidak dibaca penyusun, jadi pesan itu hanya
     datang kalau nilainya 1 saat langkah ini dijalankan.
  5. `worker.keepAwake`, sesudah T-25 diulang. Tidur worker (K25) mati secara bawaan (K27): memasang v1.3 (langkah
     1) tidak menyalakannya dan tidak mengubah `disablesleep`; tanpa setelan itu Sidekick hanya melapor. Menyalakannya
     di worker pemilik = menjalankan T-35, dengan izin pemilik untuk langkah itu: butir (a) dulu; lalu setelan
     dipindah ke otomatis dan aturan dipasang lewat tombol di app worker (jendela sandi); dicek dengan `pmset -g` di
     worker saat saklar dimatikan lalu dinyalakan, lalu sisa T-35. Langkah ini tidak menahan rilis v1.3 (K27).
  6. `queue.waitMinutes` 60 dengan `maxJobs` masih 1. Hanya `run` yang terpengaruh; dicek dengan satu `run` selagi
     worker memegang job CI: ia antre lalu jalan di worker, dan job CI berikutnya tetap mendapat jawaban seketika.
  7. `maxJobs` 2, bersama pengukuran T-32. Keadaan akhir = keputusan pemilik: 2, antre.
  8. Dua minggu sejak langkah 7: pengukuran T-34 (T58). Tidak mengubah setelan; hasilnya ke pemilik.
- Semua kunci config baru opsional dan `version` tetap 1, jadi tidak ada `config.json.bak-v<n>`.
- Rilis menurut wewenang PRD §34: sesudah tes lulus dan saat CI kosong. Cara rilis v1.3 diputuskan pemilik lewat
  K27 (03-12): dirilis sekarang, sebelum T-35 diuji di worker, dengan tidur worker mati secara bawaan. Yang harus
  benar sebelum tag, menurut penyusun: `72e3c5a` ada di `main` (tanpa itu build yang dirilis berbawaan menyala,
  berlawanan dengan K27), dan versi app dan CLI sama-sama 1.3.0. Risiko endpoint tidak resmi sudah diterima
  pemilik (PRD K20), jadi rilis publik tidak lagi menunggu jawaban itu. Catatan rilis menyebut dua perubahan
  perilaku untuk pengguna v1.2: `run` berlebih sekarang antre dan tidak jatuh ke host, dan tiap worker memuat dua
  job secara bawaan, jadi `claim` kedua pada worker yang sama berhasil. `claim` tetap tidak menunggu (K21); ia juga
  keluar 1 saat slot kosong sudah menjadi giliran `run` yang antre (K22). Catatan rilis juga menyebut aturan sudo
  untuk tidur worker (opsional, dipasang pengguna sendiri) dan cara mencabutnya. Sesudah K27 catatan rilis juga
  menyebut: tidur worker mati secara bawaan dan belum diuji di semua Mac, jadi worker berlid tertutup tetap tidur
  seperti di v1.2 sampai pengguna menyalakannya sendiri; dan tombol Aktifkan pembacaan suhu menolak di Mac yang
  folder tujuannya bukan milik root (TRD §15.7 butir 11). Tag v1.3.0, dmg, zip, dan SHA256SUMS
  seperti T21; versi app dan CLI harus sama (`tools/release.sh:7`).

### Perkiraan v1.3 (penyusun, belum dikunci)
T40 14 · T41 5 · T42 8 · T43 2 · T44 4 · T46 8 · T47 4 · T48 6 · T49 9 · T50 3 · T51 13 · T52 3 · T53 5 · T54 11 ·
T55 3 · T56 2 · T57 8 · T58 1 · T59 6 = **±115 jam** kerja maintainer, di luar waktu desainer (T45, D-36). Sebelum jawaban pemilik:
±67 jam. Sampai K24: ±101 jam. Sampai K25: ±113 jam. Sampai K26: ±114 jam. Tambahan ±34 jam dari K20 sampai K24: antre di CLI (T54) 11, antrean di app dan web (T57) 8, pesan kuota
(T55) 3, ukur dua job (T56) 2, ukur job CI dua minggu (T58) 1, revisi dokumen (T40) 7, dan masing-masing 1 di T48
dan T53. Terhadap angka sesudah K20 (±98), K21 mengurangi bersih 1 jam: T-33 sudah selesai (T41 berkurang 1),
`claim` bawaan tidak antre sehingga uji pemanggil lama tidak disentuh (T54 berkurang 1), revisi dokumen bertambah 1
(T40). K22 menambah 2: revisi dokumen (T40) dan pengukuran (T58); catatan penolakan U75 tidak mengubah angka T54.
K23 menambah 1 untuk revisi dokumen (T40); sembilan jawabannya sama dengan bawaan aman yang sudah dihitung, jadi
angka tugas lain tidak berubah. K24 menambah 1 untuk revisi dokumen (T40); empat usulan yang disetujui sudah
dihitung sebagai bawaan (T49, T51, T54). Angka T46, T47, T51, dan T57 dibuat sebelum arah desainer ada dan belum
ditinjau ulang terhadapnya (dua halaman baru di sidebar, kolom baru di Riwayat).
K25 menambah 12: tidur worker di CLI (T59) 6; setelan, tombol pasang aturan, kait keluar, dan butir kartu di app
(T51) 3; butir kesehatan dan dua pesan (T49) 1; uji aturan di worker dan ulangan T-25 (T41) 1; revisi dokumen (T40)
1. Belum dihitung: kata serta gambar D-36 dari desainer.
K26 menambah 1 untuk revisi dokumen (T40 menjadi 13). Jawaban (a) tidak menambah kerja kode: tidak ada
login terpisah yang dipelihara, dan langkah pasangnya sudah termasuk T53. `quota.claudeConfigDir` (TRD U80) sudah
dibangun di cabang `v1.3` bersama T49 dan tidak dihitung terpisah.
K27 menambah 1 untuk revisi dokumen (T40 menjadi 14). Bawaan mati (`72e3c5a`) dan tiga perbaikan 03-12 (`a2bd0dc`)
tidak punya baris sendiri di perkiraan ini, seperti perbaikan dari review desainer.
Angka di bagian ini perkiraan sebelum build. Jam yang benar-benar terpakai untuk build 02-12 tidak dicatat di
laporan build, jadi perkiraan ini belum dibandingkan dengan kenyataan. Yang belum dikerjakan dari daftar di atas:
sisa T41, sisa T53 (integrasi dan rilis), T56, T58, dan bagian T49 serta T51 yang menunggu D-36. Perbaikan dari
review desainer 03-12 tidak punya baris sendiri di perkiraan ini.
Keputusan tidak membangun sumber `9router` tidak mengurangi angka: sumber itu memang belum dihitung. Kuota sampai
tampil di `board.json` dan Telegram (T42, T44, T55): ±15 jam. Bagian worker (T48–T52, T54, T56, T58, T59): ±54 jam.

## Susulan v1.3 (03-12 dan 04-12): keadaan sesudah rilis 1.3.0, 1.3.1, dan 1.3.2
Baris T41, T53, T56, dan T58 di tabel atas diberi keadaan baru; baris lain tidak diubah. Rincian uji: TRD §15.8.
- Rilis: v1.3.0 bertag 03-12 (`e43caa5`, memuat `72e3c5a`), v1.3.1 pada 03-12 (`45da645`), v1.3.2 pada 04-12
  (`d12986d`); ketiganya dengan zip, dmg, dan `SHA256SUMS`. Tidak ada tugas bernomor untuk 1.3.1 dan 1.3.2:
  keduanya perbaikan dan tambahan kecil sesudah T53 (About; bawaan tidur worker; folder kerja per slot; `app push`
  menunggu PID; `warn[]`; tabel `usage`).
- Urutan U68 di mesin pemilik. Langkah 1 selesai. Langkah 2: host terpasang; worker tidak dibaca penyusun. Langkah
  3 dan 4 jalan (uji semua fitur 03-12). Langkah 5: T-35 dijalankan 03-12, setelan menyala dan aturan terpasang di
  worker; `worker.keepAwake` ikut dinyalakan pemilik pada uji itu, sebelum T-25 diulang (langkah 5 menulis
  sesudahnya); T-25 ulang belum. Langkah 6 dan 7 selesai: config host sekarang `maxJobs` 2,
  tanpa kunci `queue.waitMinutes` (bawaan 60), dan `claude` di `quota.exclude[]` (dibaca penyusun 04-12: kunci
  `workers[].maxJobs`, `queue`, `quota.exclude`, dan `update` saja). Langkah 8 berjalan sejak 03-12 23:43.
- Yang berubah dari jalan mundur v1.3: tidur worker sekarang menyala secara bawaan, jadi mematikannya = setelan
  mati di app worker, yang menulis `worker.disableSleep` `false`; menghapus kunci itu tidak lagi mematikan.
  Sesudah `pull-failed`, salinan job tertinggal di folder slotnya (BSD §10.1).
- Tes: 381 baris berawalan `t "` di `cli/tests/cli.sh` pada `d12986d`; keluaran tes rilis 1.3.2 di luar repo memuat
  399 baris lulus tanpa baris gagal. Tidak dijalankan penyusun. Laporan build 1.3.2 mencatat satu cek papan
  berbasis waktu yang gagal sekali lalu lulus tiga kali berturut-turut.
- Masih terbuka dari v1.3: T-25 ulang, sisa T-27, T-28, sisa T-30 dan T-31, sisa T-35 (TRD §15.8), DBD D-36, dan
  bagian build yang belum dinilai desainer.

## v1.3.3 (04-12): tugas T60–T68 (pembaruan app)
Kebutuhan R93–R105 dan AC64–AC74: PRD §38. Gerbang: PRD K28 menyetujui pokoknya, dan PRD K29 (04-12) menjawab
Q46–Q55 dengan usul di PRD §38.8. Jadi T61 sampai T63 dibangun menurut usul itu, bukan bawaan aman, dan pemasangan
bisa mengunduh (Q46). T65 tidak lagi menunggu arah desainer: menurut K29 app dibangun dengan kata AFD §19–§21 dan
pola komponen yang ada, lalu desainer meninjau build (T64, DBD §16). Di v1.3 review itu dan perbaikannya jalan
sebelum rilis; mengikuti pola itu T68 menunggu T64 (bacaan penyusun, K29 tidak menyebutnya). Yang mengubah mesin
pemilik (mengganti app di host, `app push` ke worker) tetap butuh izin pemilik per langkah: K29 dibaca penyusun
sebagai jawaban atas pertanyaan desain, bukan izin untuk langkah itu.

| ID | Tugas | Kebutuhan | Bergantung | Pemilik | Status | Uji / bukti |
|---|---|---|---|---|---|---|
| T60 | Revisi enam dokumen ke v1.3.3, termasuk susulan 1.3.1 dan 1.3.2 | semua v1.3.3 | K28 | maintainer | draft 04-12 (dokumen ini); Q46–Q55 dijawab pemilik lewat K29 dan masuk dokumen pada hari yang sama; D-37 terbuka | enam dokumen memuat R92–R105 dan AC64–AC74 |
| T61 | CLI `update --check [--json] [--auto]`: satu GET ke API rilis, validasi bentuk versi, banding versi angka per angka, `state/update.json`, kunci `update.auto` dan validasinya, jeda 24 jam; `watch` memanggilnya; tiruan GitHub di tes. Sesudah K29: alamat pengganti `SIDEKICK_UPDATE_API` yang membuat prarilis ikut terbaca (Q48), dan field `devCli` (Q47) | R93, R95, R101 | T60 | maintainer | belum | AC64, AC65; AC19 tetap ≤10 dtk |
| T62 | CLI `update` (pasang): cek tujuan lebih dulu, unduh dengan pengalihan terbatas, cocokkan sha256, periksa bundel, tukar satu langkah dengan `Sidekick.app.old` tersimpan (TRD U85, termasuk pemanggil tukarnya), buka ulang dengan pola PID, mundur otomatis, tolakan (repo git, tidak bisa ditulis, tidak ada app), mulai ulang `watch` yang menunjuk bundel. Sesudah K29: daftar izin empat host (Q46); menunggu job `run` dan `--force` (TRD U90, Q52); dua pemindahan kalau tukar satu langkah tidak tersedia (Q55); pasang dari Terminal worker (Q54) | R96–R98, R101–R103 | T61 (Q46, Q47, Q51, Q52, dan Q55 dijawab lewat K29) | maintainer | belum | AC66–AC68, AC70, AC74 |
| T63 | CLI `update sync` dan pemanggilnya di `watch`: banding versi per worker, `app push` untuk yang lebih tua dan kosong, `state/update/sync.json`, pesan Telegram satu kali per versi. Sesudah K29: berlaku tiap kali worker lebih tua dari host, kunci `update.syncWorkers` (Q50); pesan dikirim saat worker yang menyala selaras dan menyebut yang tertinggal (Q49) | R99, R104 | T62 (Q49 dan Q50 dijawab lewat K29) | maintainer | belum | AC69, AC71; cek `app push` yang ada tetap lulus |
| T64 | Brief ke desainer dan arah tampilan pembaruan serta About. Sesudah K29: desainer meninjau build T65 dari tangkapan, lalu temuannya diperbaiki dan dicek ulang (pola review build v1.3) | R92, R94, R105 | T60; untuk review: T65 | **desainer** | belum; pertanyaannya di DBD §16; sesudah K29 tidak menahan T65 | DBD §16 terisi (D-37a sampai D-37k); temuan review lulus cek ulang |
| T65 | App: butir menu, S20, pengecekan berkala di worker dan di host tanpa `watch`, tahap pemasangan dan hasil sesudah buka ulang, isian Pengaturan, pembaruan tertunda di kartu worker, dua bahasa, mode demo, selftest. Sesudah K29: kata dari AFD §19–§21 dan pola komponen yang ada (DBD §16); app worker tanpa Pasang (Q54); kalimat CLI dari repo (Q47); teks menunggu job dengan Batal (Q52); tangkapan mode demo untuk review | R93–R95, R99, R100, R105 | T61–T63 (T64 tidak lagi menahan, K29; Q47, Q53, dan Q54 dijawab) | maintainer | belum | AC72; tangkapan terang dan gelap, EN dan ID, untuk T64 |
| T66 | Kontrak rilis dan dokumentasi: `tools/release.sh` memeriksa nama aset, bentuk `SHA256SUMS`, dan bentuk tag sebelum selesai; README, README bahasa Indonesia, `cli/README.md`, dan INSTALL-AGENT menulis pembaruan, satu permintaan sehari ke GitHub, cara mematikannya, dan cara mundur | R103 | T62 | maintainer | belum | rilis uji lulus pemeriksaan itu; `tools/check-private.sh` exit 0 |
| T67 | Uji nyata: sisa T-36, pembaruan host dari 1.3.2 (T-37), sinkron worker (T-38), jalur gagal (T-39), pesan Telegram (T-40). Sesudah K29 (Q48): lewat prarilis 1.3.3 dan build uji, delapan langkah di Pengujian v1.3.3 | R96–R99, R104 | T62, T63, T65; prarilis 1.3.3 terbit; izin pemilik untuk langkah yang mengubah host dan worker | maintainer | T-36 sebagian (04-12); sisanya belum | catatan per butir di luar repo; AC73 |
| T68 | Rilis v1.3.3. Sesudah K29 (Q48): prarilis yang lulus T67 dijadikan rilis terbaru; mesin pemilik sudah berversi 1.3.3 dari T67 | semua | T61–T67, termasuk review T64 (bacaan penyusun atas pola v1.3); T70–T72 (K30, lihat bagian T69–T72); wewenang rilis PRD §34 | maintainer | belum | `releases/latest` menjawab 1.3.3; host dan worker berversi 1.3.3; pengecekan berikutnya menjawab sudah terbaru |

### Pengujian v1.3.3
- Tiruan GitHub = tiruan `curl` yang ada (`cli/tests/fake-bin/curl`), diperluas seperti untuk kuota: alamat yang
  cocok dengan `SIDEKICK_UPDATE_API` dan `SIDEKICK_UPDATE_DL` dijawab dari berkas di folder tiruan, dengan kode dan
  header pengalihan yang bisa diatur, dan tiap permintaan dicatat (metode, alamat). Dari catatan itu dicek: satu
  permintaan per 24 jam (AC64), nol permintaan saat mati (AC65), hanya `https` ke daftar izin (AC66), dan nol
  unduhan saat ditolak (AC68, AC70). Tidak ada tes yang menghubungi GitHub.
- Rilis tiruan dibuat di dalam skrip tes: bundel kecil berisi Info.plist dan CLI karangan, di-zip dengan `ditto`,
  dengan `SHA256SUMS` yang dihitung saat itu. Varian: sha salah, baris zip tidak ada, zip terpotong, zip berisi
  jalur `..`, versi di bundel tidak sama dengan tag, macOS minimum terlalu tinggi.
- `codesign` ditiru sebagai fungsi yang diekspor (pola `pmset`), karena bundel karangan tidak bertanda tangan; satu
  cek terpisah menjalankan `codesign` asli atas bundel hasil `app/build.sh` kalau bundel itu ada.
- Tujuan pemasangan di tes = folder di bawah HOME tiruan (`SIDEKICK_APP`); tes tidak pernah menyentuh
  `/Applications`. Folder yang tidak bisa ditulis dibuat dengan `chmod`. Tukar (TRD U85) diuji dengan
  `/usr/bin/ruby` asli (isi `Sidekick.app` dan `Sidekick.app.old` dicek), dan dengan `ruby` tiruan yang gagal.
  Sesudah K29 (PRD Q55) hasil yang kedua: terpasang lewat dua pemindahan, `Sidekick.app.old` berisi bundel lama,
  dan keluaran menyebut jalan yang dipakai (sebelum K29: keluar 4 tanpa unduhan).
- Sesudah K29, cek tambahan di tes:
  - Tunggu job (TRD U90, AC74): berkas `state/running/` karangan ber-`kind` `run` dengan PID hidup → `update`
    menunggu dan bundel belum berubah; PID dimatikan → lanjut; `--force` → tidak menunggu; berkas ber-`kind`
    `external` tidak ditunggu; diputus selagi menunggu → keluar 130 dan folder unduhan terhapus.
  - Daftar izin (Q46): pengalihan ke tiap host di daftar diikuti; ke host di luar daftar, ke `http`, dan pengalihan
    kedua ditolak tanpa unduhan.
  - Prarilis (Q48): tanpa alamat pengganti diabaikan; dengan `SIDEKICK_UPDATE_API` terbaca.
  - `devCli` (Q47): true dan false di `update --check --json`.
  - Penyelarasan (Q50): `update.syncWorkers` `false` → nol `app push`; host berversi lebih tinggi tanpa lewat
    `update` → `app push`.
  - Pesan (Q49): satu worker mati → pesan terkirim sekali dengan namanya; worker itu menyala → `app push` tanpa
    pesan kedua.
  - Peran worker (Q54): `update` memasang dan tidak menjalankan `update sync`.
- Buka ulang memakai tiruan `pgrep`, `open`, dan `osascript` yang sudah ada untuk `app push`
  (`cli/tests/cli.sh:1159`–`1192`), termasuk kasus keluar lambat; mundur otomatis diuji dengan `open` tiruan yang
  tidak pernah menghasilkan PID baru.
- Repo git (AC70): CLI disalin ke folder tiruan yang memuat `.git`, lalu ke folder tanpa itu. Temuan penyusun: CLI
  di dalam hasil `app/build.sh` berada di bawah pohon kerja repo, jadi menurut TRD U88 ia juga menolak; uji nyata
  memakai app yang terpasang atau salinan di luar repo.
- Sinkron (AC69): worker tiruan dengan `state/health/<worker>.json` berversi lebih tua, sama, dan lebih baru;
  worker sibuk = slot yang di-`claim` (pola antre). Pesan (AC71) dibaca dari Telegram tiruan.
- Jam 24 jam dan jeda sesudah gagal dipalsukan dengan `SIDEKICK_CLOCK`.
- Uji nyata (T67), dengan tangan dan tidak di CI. Sesudah K29 (PRD Q48) urutannya lewat prarilis, delapan langkah.
  Cara teknisnya di TRD §16.4. Langkah bertanda izin mengubah mesin pemilik dan butuh izin pemilik untuk langkah
  itu; menerbitkan prarilis mengikuti wewenang rilis PRD §34.
  1. Build uji dibuat `app/build.sh`: kode 1.3.3 bernomor versi 1.3.2, nomor build di atas 7. Tidak diterbitkan.
  2. Rilis 1.3.3 diterbitkan sebagai prarilis dengan zip, dmg, dan `SHA256SUMS`. Sisa T-36 dibaca di repo ini:
     `releases/latest` tetap menjawab 1.3.2, `releases/tags/v1.3.3` menjawab prarilis itu, dan unduhan asetnya
     dialihkan ke host di daftar izin. Kalau `releases/latest` menjawab prarilis itu, dasar Q48 tidak berlaku:
     prarilis ditarik saat itu juga dan pemilik ditanya lagi.
  3. Izin. Build uji dipasang dengan tangan di host; bundel 1.3.2 asli disimpan di luar `/Applications`. Worker
     tetap 1.3.2 asli: nomor versinya sama, jadi tidak ada `app push`.
  4. Izin. T-37 dari Terminal, dengan `update.syncWorkers` `false` supaya worker belum disentuh: `update --check`
     keluar 10, lalu `update`.
  5. Izin. T-37 dari app: langkah 3 diulang, lalu Periksa Pembaruan… dan Pasang. Ini yang menguji app menutup
     dirinya dari tombol Pasang, tahap yang dilepas dari app, dan kalimat Q47.
  6. Izin. `update.syncWorkers` dikembalikan: T-38 (worker ikut tanpa klik, karena lebih tua dari host: Q50) dan
     T-40.
  7. T-39, jalur gagal, dengan folder tujuan pengganti; tidak menyentuh `/Applications`.
  8. Lulus, dan review T64 lulus → T68: prarilis dijadikan rilis terbaru, `releases/latest` dibaca lagi (1.3.3
     dengan `digest` yang sama), dan `update --check` tanpa alamat pengganti keluar 0. Gagal di langkah mana pun →
     prarilis ditarik, host kembali ke bundel 1.3.2 asli, worker yang sudah berganti kembali lewat
     `Sidekick.app.old`, diperbaiki, lalu diulang dari langkah 1. Nomor untuk terbitan ulang (1.3.3 lagi dengan tag
     dipindah, atau nomor berikutnya) tidak diatur K29 dan belum diputuskan.
  Syarat lulus per butir:
  - T-36: sisa kontrak GitHub (TRD §16.4).
  - T-37, pembaruan host dari 1.3.2 (langkah 4 dan 5). Sebelum mulai: tidak ada job yang
    berjalan atau antre, CI kosong, dan salinan `Sidekick.app` 1.3.2 disimpan di luar `/Applications`. Lulus kalau:
    sha cocok, app terbuka lagi dengan versi baru, `Sidekick.app.old` berisi 1.3.2, `Sidekick.app` tidak pernah
    hilang selama tukar (jalan satu langkah, TRD U85), config tidak berubah, `watch`
    dan halaman web menjawab, dan `status` membaca worker.
  - T-38, sinkron worker: lima keadaan di TRD §16.4 (empat sebelum K29). Lulus kalau worker kosong berversi sama dengan host dalam dua
    pembacaan kesehatan, `disablesleep` tetap dipegang selama `app push`, dan worker sibuk tidak pernah kehilangan
    job.
  - T-39, jalur gagal, dengan folder tujuan pengganti. T-40, pesan Telegram: satu pesan, dengan nama worker yang
    tertinggal bila ada (K29, PRD Q49).
  - Tidak bisa diuji di mesin pemilik: macOS 14 dan 15, dan akun bukan admin. App yang menutup dirinya sendiri dari
    tombol Pasang dulu masuk daftar ini; sesudah K29 ia diuji di langkah 5.
- `tools/check-private.sh` wajib exit 0 sebelum setiap push.

### Rilis dan jalan mundur v1.3.3
- Mematikan pengecekan: `update.auto` `false` di tiap mesin. Mematikan penyelarasan: `update.syncWorkers` `false`
  di host (PRD Q50). `state/update.json` dan folder `state/update/` boleh dihapus kapan saja; akibatnya pengecekan
  berikut mengirim satu permintaan dan versi yang sudah terpasang bisa diberitahukan sekali lagi.
- Mundur sesudah pembaruan, di mesin itu: tutup app; hapus `Sidekick.app`; kembalikan `Sidekick.app.old` ke nama
  itu; buka. Hanya satu generasi. Mundur lebih jauh = pasang dari rilis lama. Di host, sesudah mundur matikan
  penyelarasan atau kembalikan worker dengan cara yang sama: worker yang lebih baru dari host tidak diturunkan.
- Mundur ke 1.3.2: CLI 1.3.2 mengabaikan kunci `update` dan tidak membaca `state/update/`.
- Sesudah K29 (PRD Q48): di mesin pemilik 1.3.3 terpasang lewat pembaru dari build uji (T67). Pengguna lain yang
  memakai 1.3.2 memasang 1.3.3 dengan tangan, karena 1.3.2 belum punya pembaru; pembaru pertama kali dipakai
  pengguna lain pada rilis sesudah 1.3.3.
- Sejak 1.3.3 kesalahan rilis sampai ke pengguna lewat pembaru. Sebelum rilis dijadikan terbaru: `SHA256SUMS`
  dicek terhadap aset yang sudah diunggah, bukan hanya terhadap berkas lokal, dan versi di bundel sama dengan tag.
  Rilis yang salah ditarik dengan menjadikannya prarilis atau menghapusnya; mesin yang sudah memasangnya mundur
  lewat `Sidekick.app.old`.
- Catatan rilis menyebut: Sidekick sekarang menghubungi GitHub sekali sehari dan cara mematikannya; pembaruan
  dipasang atas klik; worker diselaraskan dari host tanpa klik; unduhan tidak dinotarisasi dan pembaru memeriksa
  sha256 dari rilis yang sama (PRD Q51; K29: risiko itu diterima pemilik untuk 1.3.3, dan tanda tangan rilis
  dirancang untuk rilis sesudahnya).
- Rilis menurut wewenang PRD §34: sesudah tes lulus dan saat CI kosong.

### Perkiraan v1.3.3 (penyusun, belum dikunci)
T60 4 · T61 4 · T62 9 · T63 4 · T65 8 · T66 2 · T67 4 · T68 2 = **±37 jam** kerja maintainer, di luar waktu
desainer (T64). Angka T65 dibuat sebelum arah desainer ada. Angka itu dibuat dengan bawaan aman. K29 memilih usul,
jadi yang belum terhitung: alamat pengganti prarilis dan `devCli` (T61), tunggu job, `--force`, dan jalan dua
pemindahan (T62), saklar penyelarasan dan pesan dengan worker tertinggal (T63), build uji dan dua kali T-37 (T67).
Perkiraan penyusun untuk tambahan itu, belum dikunci: T61 +1 · T62 +2 · T63 +1 · T67 +2 = +6, jadi **±43 jam**,
di luar T64 dan perbaikan temuan review. Tanda tangan rilis tidak masuk 1.3.3 (Q51) dan app worker tidak memasang
(Q54), jadi keduanya tidak menambah.

## v1.3.3 (04-12): tugas T69–T72 (warna kuota, PRD K30)
Kebutuhan R106–R108 dan AC75–AC78: PRD §39. Gerbang: PRD K30 menyetujui usulannya. Q56 dan Q57 punya bawaan aman
yang sama dengan usulnya, jadi tidak menahan. DBD D-38 terbuka dan menurut K30 tidak menahan kode: build jalan
dengan token usulan maintainer (DBD §17), lalu ditinjau. Pekerjaan ini tidak menyentuh CLI, config, atau mesin
pemilik; pemasangannya ikut T67 dan T68.

| ID | Tugas | Kebutuhan | Bergantung | Pemilik | Status | Uji / bukti |
|---|---|---|---|---|---|---|
| T69 | Revisi enam dokumen untuk K30 | R106–R108 | K30 | maintainer | draft 04-12 (dokumen ini); Q56, Q57, dan D-38 terbuka | enam dokumen memuat R106–R108, AC75–AC78, dan D-38 |
| T70 | App: token `ok` dan `caution` di `app/Sources/Theme.swift`; pita di sel jendela kuota (TRD U91, U92); selftest pita dan kontras; data demo ditambah satu jendela bersisa 0 dan satu sumber gagal dibaca dengan angka terakhir | R106–R108 | T69 | maintainer | belum | AC75, AC77 (bagian app), AC78; selftest di `app/build.sh` lulus |
| T71 | Web: `--ok` dan `--caution` terang dan gelap, kelas pita dan kelas redup di sel jendela (TRD U92); cek teks nilai token di `cli/tests/cli.sh` | R106, R107 | T70 (nilai token) | maintainer | belum | AC76, AC77 (bagian web, dari tangkapan); `cli/tests/cli.sh` lulus |
| T72 | Uji visual TRD T-41 dan tangkapan untuk desainer; review D-38, bersama review T64 kalau jadwalnya sama | R106–R108 | T70, T71 | maintainer; review: **desainer** | belum | catatan T-41 di luar repo; DBD §18 terisi; temuan review lulus cek ulang |

### Pengujian K30
- Otomatis: selftest app untuk tabel pita dan kontras token (AC75, AC78); cek teks nilai token web terhadap
  `Theme.swift` (AC76). Aturan pita di halaman web tidak punya tes otomatis (TRD §17.3); ia dicek di uji visual.
- Tes yang ada tidak boleh berubah hasilnya: AC60 (pesan Telegram di bawah `quota.lowPct`) dan cek kuota lain di
  `cli/tests/cli.sh`, karena CLI tidak disentuh.
- Uji visual (T72, TRD T-41), dengan tangan dan tidak di CI:
  1. App host dan app worker dalam mode demo, halaman Kuota: terang dan gelap, EN dan ID (delapan tangkapan).
  2. Halaman web dengan sesi masuk dan data yang sama: terang dan gelap, EN dan ID (empat tangkapan).
  3. Per sel jendela: warna angka dan isi batang disampel dari tangkapan dan dicocokkan dengan token pitanya; sisa
     71 ke atas `ok`, 30 sampai 70 `caution`, di bawah 30 `fail`, sisa 0 kata Habis.
  4. Sel redup (worker mati berdata lama, dan sumber gagal dibaca): tidak memuat `ok`, `caution`, atau `fail`.
  5. Ikon peringatan hanya di sel bersisa di bawah `quota.lowPct`; sel bersisa 19 merah tanpa ikon.
  6. Kontras angka terhadap latarnya diukur dari tangkapan: ≥ 4,5:1 di kedua mode.
  Lulus kalau butir 3 sampai 6 terpenuhi di semua tangkapan dan web sama dengan app untuk data yang sama. Gagal →
  diperbaiki di T70 atau T71, lalu tangkapan yang gagal diulang.
- `tools/check-private.sh` wajib exit 0 sebelum setiap push.

### Rilis dan jalan mundur K30
- Ikut rilis v1.3.3 (T68). Itu bacaan penyusun: pesan tugas menempatkan K30 di v1.3.3; K30 sendiri tidak menyebut
  rilisnya.
- Tidak ada kunci untuk mematikan warna, dan tidak ada data atau config yang berubah. Mundur = app sebelumnya
  (`Sidekick.app.old`); halaman web mundur bersama CLI-nya.
- Catatan rilis menyebut: angka dan batang kuota sekarang berwarna menurut sisa; merah mulai di bawah 30% dan bukan
  tanda peringatan; peringatan dan pesan Telegram tetap mengikuti `quota.lowPct`.

### Perkiraan K30 (penyusun, belum dikunci)
T69 1 · T70 2 · T71 2 · T72 1 = **±6 jam** kerja maintainer, di luar waktu desainer. Dengan itu v1.3.3 menjadi
±49 jam.

## v1.3.5 (04-12): susulan 1.3.3 dan 1.3.4, dan tugas T73–T84 (PRD K31)
### Susulan status T60–T72 (04-12 malam; tabel di atas tidak diubah)
- T61, T62, T63, T65, T66, T70, dan T71 dibangun 04-12 dan masuk rilis 1.3.3 (satu commit per tugas; T70 dan T71
  bersama). T60 dan T69 masuk `main` pada hari yang sama.
- T64 dan T72: desainer meninjau build 1.3.3 dari 30 tangkapan. Empat temuan wajib (B-1 sampai B-4) diperbaiki
  sebelum rilis; enam lainnya (B-5 sampai B-10) ditunda dan menjadi T80. Tangkapan cek ulang sudah dibuat; hasil
  cek ulangnya tidak tertulis di berkas review yang dibaca penyusun. D-37e, D-37i, dan D-37j belum dinilai.
- T67 sebagian: T-37 lewat CLI lulus (9 dtk, tukar satu langkah), T-38 butir (c) lulus sesudah 1.3.4. Belum ada
  catatannya: Pasang dari app, jalan dua pemindahan, T-38 butir lain, T-39, dan T-40 (TRD §18.1).
- T68 selesai: 1.3.3 terbit sebagai prarilis, lulus di host, lalu dijadikan rilis terbaru.
- 1.3.4 (PRD R109 dan R110) dibangun dan dirilis 04-12 di luar run dokumen, tanpa nomor tugas.

### Tugas v1.3.5
Kebutuhan R111–R121 dan AC81–AC91: PRD §41. Gerbang: PRD K31 menyetujui dua usulan pokoknya; butir lain usul
penyusun. Q58 sampai Q65 punya bawaan aman, jadi tidak menahan kode. DBD D-39 terbuka dan tidak menahan kode (pola
K29): app dibangun dengan kata kerja AFD §23, lalu desainer meninjau build. Yang mengubah mesin pemilik (daya,
lid, dan setelan worker di T82; memasang build uji) butuh izin pemilik per langkah: K31 dibaca penyusun sebagai
persetujuan atas rancangan, bukan izin untuk langkah itu.
K32 (05-12) mengganti kalimat tentang bawaan aman di atas: Q58 sampai Q65 DIJAWAB dengan usulnya masing-masing
(PRD §41.2 dan §41.7), sebagai keputusan maintainer atas izin umum pemilik, bukan jawaban pemilik per butir. Yang
dibangun usul itu (TRD U105 sampai U108 dan butir bertanda K32), bukan bawaan amannya. Kebutuhan bertambah AC92
dan AC93. Q66 (batas 120 dtk bisa dimatikan atau tidak) terbuka dan punya bawaan aman, jadi tidak menahan kode.
D-39 tetap terbuka dengan urutan yang sama. K32 juga bukan izin untuk langkah di mesin pemilik.

| ID | Tugas | Kebutuhan | Bergantung | Pemilik | Status | Uji / bukti |
|---|---|---|---|---|---|---|
| T73 | Revisi enam dokumen ke v1.3.5, termasuk susulan 1.3.3 dan 1.3.4 | R109–R121 | K31 | maintainer | draft 04-12 (dokumen ini); Q58–Q65 dan D-39 terbuka. K32 (05-12): Q58–Q65 dijawab; Q66 dan D-39 terbuka | enam dokumen memuat R109–R121, AC79–AC91, dan D-39; sejak K32 juga AC92, AC93, TRD U105–U108, dan Q66 |
| T74 | CLI, tidur menurut daya (TRD U94, U96): cabang `on`, `job`, dan `on-battery` di `awake`; `ac` dan `jobs` di `awake.json`; host menulis ulang `running.json` worker tiap siklus status; `sleepReason` dan `sleepAuto` di pembaca kesehatan; baris `sidekick health` | R111, R113 | T73 | maintainer | belum | AC81, AC83; AC61 dan AC62 lulus tanpa diubah. K32 (Q59): tugas ini juga memuat baris kedua pesan tak terjangkau di `watch` (TRD U107); bukti AC92 |
| T75 | App: penahan kedua `worker.keepAwake` selama job di baterai (TRD U95); teks sel Terjaga per alasan di kartu worker; keterangan setelan tidur di app worker (AFD §23) | R112, R113 | T74 | maintainer | belum | AC82; selftest di `app/build.sh` lulus. K32: tugas ini juga memuat petunjuk kemungkinan tidur di kartu worker tak terjangkau (Q59, TRD U107) dan baris SSD bersama serta masalah SSD untuk worker berjalur `vpn` (Q63, R117, TRD U108); selftest memuat keduanya |
| T76 | CLI, jalur (TRD U99–U101): `state/path/`, satu percobaan ulang sebelum `off unreachable`; perbaikan `ssh-test` dan baris `ssh` `doctor`; di jalur `vpn` baris `mount` jadi peringatan dan perbaikan tanpa `.local` | R116–R118 | T73 | maintainer | belum | AC86–AC88. K32 (Q63): tugas ini juga memuat kunci `ssd` di `watch` yang tidak dipasang di jalur `vpn` (TRD U108); bukti tambahan K32 di AC87 |
| T77 | CLI, `run` lewat `vpn` (TRD U97): kunci `run.vpnMaxMB` dan validasinya, ukur kiriman, `pick` `vpn-large`, satu baris pesan, lewati antre kalau semua kandidat berjalur `vpn` | R114 | T76 (`state/path/`) | maintainer | belum | AC84. K32: tugas ini juga memuat kandidat lain yang bukan `vpn` sebelum host (Q60, Q64; TRD U106), sedangkan lewati antre di kolom Tugas tetap berlaku kalau semua kandidat berjalur `vpn`, dan batas waktu kirim 120 dtk dengan `pick` `vpn-slow` (Q62; TRD U105); bukti tambahan K32 di AC84, dan AC93 |
| T78 | CLI, folder kerja (TRD U98): berkas PID, hentikan proses job, tarik hasil sebagian, hapus folder, `state/cleanup/` | R115 | T77 (kode yang sama di `run`) | maintainer | belum | AC85. K32 (Q61): hapus folder di kolom Tugas dibaca pembersihan yang sama dengan akhir job sukses, nama di `syncExclude` ditinggal, juga untuk `state/cleanup/`; bukti AC85 butir (e) versi K32 |
| T79 | `usage`: judul di luar perataan tabel (TRD U102). Kalimat kepala Kuota di app, EN dan ID (TRD U103) | R119, R120 | T73 | maintainer | belum | AC89, AC90 |
| T80 | Enam temuan desainer B-5 sampai B-10 (TRD U104, DBD §19): lipatan web, tombol di S20, perintah sebagai kode, pita perangkat web, tombol Unduh, baris tertunda di kartu worker | R121 | T73; B-8 menunggu nilai dari desainer (D-39d) | maintainer | belum | AC91 |
| T81 | Dokumentasi pengguna: tidur di baterai, ambang vpn dan `run.vpnMaxMB`, perbaikan `doctor` yang baru, di README (EN dan ID), `cli/README.md`, `INSTALL-AGENT.md`, dan `cli/config.example.json` | R111, R114 | T74–T78 | maintainer | belum | `tools/check-private.sh` exit 0 |
| T82 | Uji nyata TRD T-42 sampai T-46: tidur di baterai, `caffeinate` dan lid, `run` kecil dan besar lewat `vpn`, run terputus, jalur yang hilang sesaat | R111–R115, R118 | T74–T78 terpasang di host dan worker; izin pemilik per langkah; worker di baterai dan di luar LAN | maintainer; hadir: **pemilik** | belum. K33: dijalankan sebagian 05-12: T-42 lulus, T-43 dan T-44 sebagian, T-45 dan T-46 tidak ada di catatan uji itu (TRD §18.4) | catatan per butir di luar repo |
| T83 | Tangkapan mode demo untuk desainer dan review D-39 (TRD T-47); temuannya diperbaiki dan dicek ulang | R113, R120, R121 | T75, T79, T80 | maintainer; review: **desainer** | belum | DBD §19 terisi untuk D-39; temuan review lulus cek ulang |
| T84 | Rilis v1.3.5 | semua | T74–T83; T-42, T-44, dan T-45 lulus (bacaan penyusun: T-43 dan T-46 cukup tercatat) | maintainer | belum. K33: bertag pada `25fa62c` dan terbit sebagai rilis terbaru 05-12 07:25 WITA. Catatan uji 05-12 yang dibaca penyusun mulai 07:55, sesudah rilis itu, dan tidak memuat T-45. Satu commit sebelum tag menyebut temuan langsung lewat `vpn` (`53b7831`); catatan uji untuk itu tidak ada di bahan penyusun | `releases/latest` menjawab 1.3.5; host dan worker berversi 1.3.5 |

### Pengujian v1.3.5
- Otomatis, di `cli/tests/cli.sh` dengan pola yang ada:
  - Tidur (AC81, AC83): tiruan `pmset` sudah membaca berkas baterai per worker tiruan. Tiga isi baterai yang ada di
    tes semuanya di bawah 20%, dan tanpa berkas itu tiruan menjawab tersambung listrik, jadi tes yang ada tidak
    berubah hasilnya. Tambahan: baterai 80% tanpa charger dengan dan tanpa `running.json`, `running.json` tua,
    dan Mac tanpa baterai.
  - `run` lewat `vpn` (AC84): tiruan `rsync` (15 baris, belum mengenal `--stats`) diperluas supaya menjawab
    `--dry-run --stats` dalam dua bentuk baris (TRD §18.2 butir 9) dengan ukuran yang bisa diatur, dan mencatat
    tiap panggilan; dari catatan itu dicek nol kiriman saat `vpn-large`.
  - Folder kerja (AC85): tiruan `rsync` dibuat gagal sesudah menulis sebagian; `run` diberi TERM; tiruan `ssh`
    dibuat tak terjangkau saat pembersihan, lalu hidup lagi.
  - Jalur (AC86–AC88): tiruan `ssh` gagal sekali lalu berhasil, dan gagal dua kali; alias dengan dan tanpa Host di
    config ssh tiruan; `doctor` dengan worker di `vpn` tanpa mount.
  - `usage` (AC89): letak kolom MODEL di keluaran teks. Baris karangan yang ada di tes bernama provider 2 huruf;
    AC89 butuh satu baris tambahan bernama 11 huruf.
- Selftest app (`app/build.sh`): teks sel Terjaga per alasan, penahan kedua, kalimat Kuota (AC82, AC90).
- Tidak ada tes yang memakai jaringan atau mengubah `pmset` sungguhan.
- K32, tambahan otomatis di berkas yang sama:
  - AC92 (Q59): dokumen kesehatan tiruan ber-`sleepReason` `on-battery`, worker dibuat tak terjangkau, satu putaran
    `watch`; pesan dibaca dari berkas kiriman tiruan Telegram yang sudah ada (`cli/tests/cli.sh:268`). Dicek: satu
    pesan, dua baris; dengan `sleepReason` `on` satu baris.
  - AC93 (Q62): `SIDEKICK_TIMEOUT` menunjuk tiruan yang keluar 124 tanpa menjalankan kiriman. Dicek: `pick`
    `vpn-slow`, `fallback` true, slot kosong, satu baris stderr; di jalur `lan` tiruan itu tidak dipanggil.
  - AC84 tambahan (Q60, Q64): dua worker tiruan, satu `vpn` dan satu `lan`; `--on` ke worker `vpn`.
  - AC85 butir (e) (Q61): folder kerja tiruan berisi satu nama `syncExclude`; nama itu masih ada sesudah run
    diputus.
  - AC87 tambahan (Q63): worker tiruan di `vpn` dengan `ssd` false; `state/watch/problems` tanpa kunci `ssd`.
  Selftest app: petunjuk kemungkinan tidur di kartu worker tak terjangkau, dan teks baris SSD bersama untuk worker
  berjalur `vpn`.
- Uji nyata (T82), dengan tangan dan tidak di CI; rinciannya TRD §18.4:
  1. Izin. T-42 di depan worker: dicolok, dicabut tanpa job, lid ditutup 2 menit, job 5 menit di baterai dengan
     lid ditutup, job selesai, dicolok lagi. Ini uji tidur di baterai yang diminta K31.
  2. Izin. T-43: setelan tidur worker dimatikan, `worker.keepAwake` dinyalakan, tiga keadaan dengan lid ditutup;
     setelan dikembalikan sesudahnya.
  3. T-44 dengan worker di luar LAN: folder sekitar 5, 49, dan 60 MB, lalu 60 MB dengan ambang 100, lalu 60 MB
     lewat LAN. Ini uji `run` kecil dan besar lewat `vpn` yang diminta K31.
  4. T-45: empat cara memutus run, dengan isi `~/.sidekick/work/` di worker dibaca sebelum dan sesudah.
  5. T-46: 200 ssh dan 50 `tools` berturut lewat `vpn`.
  Lulus T-42: tiap perubahan terjadi dalam dua siklus, job dengan lid tertutup selesai dan hasilnya kembali, dan
  tidak ada pesan Telegram selain yang sudah ada. Lulus T-44: (a), (b), (d), dan (e) dikirim, (c) mulai di host
  dalam 5 dtk. Lulus T-45: nol folder tertinggal kecuali butir (d). T-43 dan T-46 tidak punya syarat lulus:
  hasilnya menentukan teks kartu dan angka di TRD U100.
  K32 mengubah syarat lulus ini. T-42: pesan tak terjangkau boleh membawa baris kemungkinan tidur (Q59), selain
  itu tetap tanpa pesan baru. T-44: (a), (b), dan (d) lulus kalau dikirim, atau kalau sesudah sekitar 120 dtk job
  mulai di host dengan `pick` `vpn-slow` tanpa kiriman tertinggal di worker (Q62); (c) dan (e) tidak berubah.
  T-45: nol kiriman atau hasil tertinggal kecuali butir (d); nama di `syncExclude` boleh tersisa (Q61). Q64 tanpa
  uji nyata selama host hanya punya satu worker.
- Uji visual (T83, TRD T-47): tangkapan mode demo, terang dan gelap, EN dan ID; data demo ditambah satu worker
  di baterai tanpa job dan satu di baterai dengan job.
- `tools/check-private.sh` wajib exit 0 sebelum setiap push.

### Rilis dan jalan mundur v1.3.5
- Host diperbarui dulu, lalu worker lewat penyelarasan (R99): host 1.3.4 yang membaca worker 1.3.5 menulis tidur
  dimatikan di luar Sidekick selama job di baterai (TRD §18.6).
- Yang berubah bagi pengguna begitu diperbarui, tanpa menyetel apa pun: worker di baterai tanpa job tidur seperti
  biasa, dan `run` lewat `vpn` dengan kiriman 50 MB ke atas jalan di host.
  K32 menambah: kiriman lewat `vpn` yang belum selesai dalam 120 dtk pindah ke host (pada sambungan seperti 04-12
  itu berarti hampir semua kiriman, sesudah menunggu 120 dtk); pesan SSD terputus tidak lagi terkirim untuk worker
  berjalur `vpn`; dengan lebih dari satu worker, kiriman besar pindah ke worker `cable` atau `lan` lebih dulu.
- Mematikan batas ukuran: `run.vpnMaxMB` 0 di config host (perilaku 1.3.4).
  K32: itu tidak mematikan batas waktu 120 dtk; dengan bawaan aman PRD Q66 tidak ada kunci untuk itu, dan jalan
  mundurnya app sebelumnya di host. Kalau Q66 dijawab dengan usulnya, 0 mematikan keduanya.
- Tidak ada kunci untuk kembali menahan tidur di baterai tanpa job (di luar lingkup, PRD §41.4). Yang ada: colok
  worker itu, atau mundur ke app sebelumnya di worker.
- `state/path/` dan `state/cleanup/` boleh dihapus kapan saja. Akibat menghapus `state/cleanup/`: folder kerja
  yang tercatat di sana tidak dihapus lagi.
- Mundur ke 1.3.4, per mesin: `Sidekick.app.old` (IPD, jalan mundur v1.3.3). CLI 1.3.4 tidak memvalidasi kunci
  `run` dan tidak membaca dua folder state itu; app 1.3.4 mengabaikan field yang tidak ia kenal di `awake.json`
  dan dokumen kesehatan (bacaan kode, tidak dijalankan).
- Catatan rilis menyebut: tidur worker sekarang hanya ditahan saat dicolok atau selama ada job; batas 50 MB di
  jalur `vpn` dan cara mengubahnya; run yang terputus tidak lagi meninggalkan folder di worker; perbaikan
  `doctor`, `ssh-test`, `tools`, dan `usage`; kalimat Kuota yang baru. K32: juga batas waktu kirim 120 dtk di
  jalur `vpn`, dan SSD yang tidak ter-mount di jalur `vpn` tidak lagi dilaporkan sebagai masalah.
- Rilis menurut wewenang PRD §34: sesudah tes lulus dan saat CI kosong.

### Perkiraan v1.3.5 (penyusun, belum dikunci)
T73 4 · T74 4 · T75 3 · T76 4 · T77 3 · T78 4 · T79 1 · T80 3 · T81 1 · T82 4 · T83 1 · T84 1 = **±33 jam** kerja
maintainer, di luar waktu desainer dan perbaikan temuan review. T82 butuh pemilik hadir di depan worker untuk T-42
dan T-43, dan worker di luar LAN untuk T-44.
K32 menambah kira-kira 4 jam (perkiraan penyusun, belum dikunci): T74 +0,5 · T75 +1 · T76 +0,5 · T77 +2, jadi
**±37 jam**. T78 tidak bertambah: pembersihannya memakai cara yang sudah ada di akhir job sukses.

## v1.3.6 (05-12): tidur sesudah job di baterai, tugas T85–T88 (PRD K33; diperluas K34)
### Susulan status T73–T84 (05-12; tabel di atas tidak diubah selain T82 dan T84)
Dari riwayat git dan halaman rilis, bukan dari catatan build:
- T74 sampai T81 masing-masing punya commit bernomor tugas itu pada 05-12 (T79 dan T80 bersama); T83 punya commit
  persiapan tangkapan. Kolom Status di tabel masih menulis belum.
- Sesudah commit rilis ada perbaikan berjudul review desain B-11 sampai B-15 dan B-17 sampai B-19 (`3b4b4f4`).
  Temuan bernomor itu belum ada di DBD §19; isinya tidak dibaca penyusun.
- Selisih rancangan v1.3.5 dengan build-nya belum ditulis di dokumen mana pun (TRD §18).

### Tugas v1.3.6
Kebutuhan R122 dan AC94: PRD §42. Gerbang: PRD K33. Menurut pesan tugas rilis ini perbaikan saja, dengan fitur
dibekukan sejak 05-12. Q67 terbuka dan punya bawaan aman, jadi tidak menahan kode. Langkah di mesin pemilik (daya
dan lid di T87; memasang build) tetap butuh izin pemilik per langkah: K33 dibaca penyusun sebagai persetujuan atas
perbaikan itu, bukan izin untuk langkah tersebut.
K34 (05-12): Q67 dijawab pemilik ("sekalian", menurut pesan tugas), dan perbaikan diperluas ke setiap pelepasan
`disablesleep` dari 1 ke 0 di baterai dengan lid tertutup (PRD §42.2, TRD U109). Tidak ada tugas baru: T85 dan T86
melebar, T87 butir (c) mendapat harapan. Bagian K33 di-commit pada `0ae23ea` di cabang `v136`; perluasan K34 ada
di pohon kerja di atasnya, belum di-commit. Izin per langkah di mesin pemilik tetap seperti di atas.

| ID | Tugas | Kebutuhan | Bergantung | Pemilik | Status | Uji / bukti |
|---|---|---|---|---|---|---|
| T85 | Revisi dokumen untuk K33: hasil uji nyata 05-12 dan perbaikan v1.3.6 | R122 | K33 | maintainer | draft 05-12 (dokumen ini); Q67 terbuka. K34: direvisi 05-12, Q67 dijawab | enam dokumen memuat K33; PRD §42, TRD U109 dan T-48, AC94. K34: enam dokumen memuat K34 |
| T86 | CLI (TRD U109): di `awake`, sesudah `disablesleep` diterapkan, pada perpindahan `job` → `on-battery` dengan lid tertutup: tulis `awake.json`, lalu satu `pmset sleepnow`. Tiruan `pmset sleepnow` dan `ioreg` di tes. Nomor versi 1.3.6 di CLI dan app. K34: syaratnya diganti menjadi setiap pelepasan 1 ke 0 dengan `ac` false dan lid tertutup; tiga cek lagi di tes | R122 | K33; K34 | maintainer | ada di pohon kerja 05-12, belum di-commit (dibangun di luar run dokumen ini). K34: bagian K33 di-commit pada `0ae23ea`; perluasan K34 di pohon kerja 05-12, belum di-commit (juga dibangun di luar run dokumen ini) | AC94: empat cek berlabel T-43 lulus; seluruh `cli/tests/cli.sh` dijalankan penyusun pada pohon kerja itu 05-12: 556 cek, nol gagal. K34: tiga cek berlabel Q67 lulus; dijalankan ulang seluruhnya 05-12: 559 cek, nol gagal |
| T87 | Uji nyata TRD T-48 dengan worker 1.3.6: (a) lid ditutup selagi job, (b) lid terbuka, (c) charger dicabut dengan lid tertutup (bahan Q67). K34: butir (c) sekarang punya harapan, tidur | R122 | T86 terpasang di worker; izin pemilik per langkah; worker di baterai | maintainer; hadir: **pemilik** | belum | catatan per butir di luar repo |
| T88 | Rilis v1.3.6 | R122 | T86; usul penyusun: T-48 butir (a) dan (b) lulus dulu, butir (c) cukup tercatat. K34: butir (c) sekarang punya syarat lulus; usul penyusun: ketiganya lulus dulu | maintainer | belum | `releases/latest` menjawab 1.3.6; worker berversi 1.3.6 |

### Pengujian v1.3.6
- Otomatis, di `cli/tests/cli.sh` sesudah blok AC81: tiruan `pmset` menulis satu baris per `sleepnow` ke berkas di
  worker tiruan; tiruan `ioreg` menjawab lid tertutup selama ada berkas penanda. Empat cek (AC94): lid terbuka di
  akhir job → nol; `job` → `on-battery` dengan lid tertutup → satu, `reason` `on-battery`; siklus berikutnya →
  tetap satu; dicolok dengan lid tertutup, job datang dan selesai → tetap satu. Tidak dicek: urutan tulis
  `awake.json` sebelum `sleepnow`, cabang `failed`, dan Mac tanpa lid.
  K34: tiga cek lagi, berlabel Q67 (AC94 (e) sampai (g)): charger dicabut dengan lid tertutup tanpa job → satu
  lagi; saklar dimatikan selagi job di baterai dengan lid tertutup → satu lagi; hal yang sama dengan lid terbuka
  → tidak bertambah. Tidak dicek di repo: pelepasan baterai rendah, host tidak terdengar, `awake off`, `push`,
  cabang `failed`, dan sumber daya tidak terbaca; penyusun menjalankannya sekali dengan tiruan di luar repo (TRD
  §18.4). Tetap tidak dicek di mana pun: urutan tulis `awake.json` sebelum `sleepnow`, dan Mac tanpa lid.
- Selftest app tidak bertambah: app tidak berubah selain nomor versinya. `app/build.sh` tidak dijalankan dalam
  revisi ini.
- Uji nyata (T87), dengan tangan dan tidak di CI; rinciannya TRD §18.4, T-48. Penguji tidak memanggil ssh ke
  worker selama menunggu tidur: pada uji 05-12 dua pengamatan menyesatkan berasal dari ssh berkala penguji (TRD
  §18.2 butir 21).
  Lulus T-48: (a) job selesai dan hasil kembali, lalu dalam dua siklus worker tidak menjawab dan log `pmset`
  memuat baris masuk tidur; (b) worker tetap bangun dengan lid terbuka. Butir (c) tidak punya syarat lulus:
  hasilnya bahan Q67.
  K34: butir (c) sekarang punya syarat lulus: dalam dua siklus sesudah charger dicabut worker tidak menjawab, dan
  log `pmset` memuat baris masuk tidur sesudah jam itu. Sebab pelepasan lain tidak punya butir uji nyata.
- `tools/check-private.sh` wajib exit 0 sebelum setiap push.

### Rilis dan jalan mundur v1.3.6
- Yang berubah bagi pengguna begitu worker diperbarui, tanpa menyetel apa pun: worker di baterai dengan lid
  tertutup ditidurkan sesudah job terakhirnya selesai. Worker itu lalu tampil tak terjangkau di host dan satu
  pesan terkirim, sampai lid dibuka atau charger dipasang.
  K34: worker juga ditidurkan saat `disablesleep` dilepas karena sebab lain di baterai dengan lid tertutup: charger
  dicabut, baterai di bawah 20%, host tidak terdengar 10 menit, saklar dimatikan, atau app worker ditutup. Job
  yang masih jalan di worker itu terputus saat itu. Pesannya tidak sama untuk tiap sebab (TRD §18.6).
- Perbaikannya ada di CLI yang ikut di dalam bundel app, jadi worker mendapatkannya lewat penyelarasan (R99)
  sesudah host diperbarui. Tidak ada syarat campuran versi: tidak ada nilai, field, atau berkas baru.
- Tidak ada kunci untuk mematikan perilaku ini (di luar lingkup, PRD §42.4). Yang ada: colok worker itu, biarkan
  lid terbuka, atau mundur ke app sebelumnya di worker.
- Mundur ke 1.3.5, per mesin: `Sidekick.app.old` (jalan mundur v1.3.3). Tidak ada berkas atau state yang perlu
  dibersihkan. Akibatnya perilaku 1.3.5 kembali: sesudah job dengan lid tertutup di baterai worker tetap bangun.
- Catatan rilis menyebut: worker di baterai dengan lid tertutup sekarang tidur sesudah job terakhirnya selesai,
  dan yang belum ditutup (PRD Q67).
  K34: Q67 dijawab, jadi bagian yang belum ditutup gugur. Catatan rilis menyebut semua sebab pelepasan di atas,
  bahwa job yang masih jalan terputus, dan yang tetap tidak ditidurkan: pelepasan saat tersambung listrik.
- Rilis menurut wewenang PRD §34: sesudah tes lulus dan saat CI kosong.

### Perkiraan v1.3.6 (penyusun, belum dikunci)
T85 1 · T86 0,5 (sudah ada) · T87 1 · T88 0,5 = **±3 jam** kerja maintainer. T87 butuh pemilik hadir di depan
worker.

## v1.4 (07-12): mesin di papan, papan di worker, kerja berat dibagi, tugas T89–T100 (PRD K35)
### Tugas v1.4
Kebutuhan U110–U124 dan AC95–AC106: PRD §43. Gerbang: PRD K35 menyetujui lingkup lima butir; PRD K36 (07-12)
menjawab Q68–Q73 (C2 mati bawaan dengan pola render saja, slot penuh antre, ambang C3 1 inti/5 menit, isi papan
worker, tanpa sasaran angka). Rincian teknis lain tetap usul penyusun, belum ditinjau pemilik. Langkah di mesin
pemilik (memasang build, mengubah PATH agen, menyalakan `auto`) butuh izin pemilik per langkah: K35 dan K36 dibaca
penyusun sebagai keputusan lingkup/opsi, bukan izin untuk langkah itu.

| ID | Tugas | Kebutuhan | Bergantung | Pemilik | Status | Uji / bukti |
|---|---|---|---|---|---|---|
| T89 | Revisi enam dokumen ke v1.4 (K35 + K36) | U110–U124 | K35, K36 | maintainer | draft 07-12 (dokumen ini); K36 diterapkan, konflik 5–12 dan dependensi T92 ← T98 dicatat selesai di `docs/CATATAN-RUN-v14.md`; D-40–D-43 terbuka | enam dokumen memuat K35/K36; cek ID dan cek mekanis di catatan run |
| T90 | Arah desainer untuk blok Mesin, tanda kerja berat, dan Papan worker (DBD D-40 sampai D-43) | U110, U111, U114, U115, U123 | T89; brief ke desainer | **desainer** | selesai 08-12: D-40–D-43 dan D-39d dijawab, disalin ke DBD §21 | jawaban tertulis di DBD §21 |
| T91 | CLI: `machines[]` dan `machinesAt` di `board_json`; syarat tulis ulang `board.json` saat keadaan mesin berubah (TRD U110–U112) | U110, U111, U112 | T89 | maintainer | CLI selesai 07-12 (`bcbb12d`): `machines[]`/`machinesAt` di `board --json` dan `board.json`; `watch` menulis ulang saat ringkasan mesin berubah. Tampilan umur di app/web (AC96) ikut T92 | AC95, AC96 |
| T92 | App host dan web: blok Mesin (AFD S21), termasuk tanda `heavy[]` dari T98 | U110, U111, U112, U123 | T91; T98; T90 | maintainer | build 08-12 (`2e4b758`): blok Mesin app (`Machines.swift`) dan web, tanda `heavy[]`, `latencyMs`/`iface`/`since` di `machines[]`; selftest + v14.sh + cli.sh hijau; tangkapan demo dikirim ke desainer. Belum: review desainer, T-49 | selftest app; tangkapan demo; T-49 |
| T93 | CLI/web: cache tersaring dengan batas BYTE/512 kartu, mode 600/700, ssh status `cap 20` + pengakuan, pencabutan semua versi terjangkau; `watch`/web worker statis DAN login hanya memakai salinan, menolak aksi (TRD U113) | U113, U114, U115 | T91 | maintainer | CLI selesai 07-12 (`bcbb12d`, `dc1c2f2`): salinan tersaring, 512 kartu/batas byte, 600/700, `cap 20` + pengakuan, pencabutan saat `board.toWorkers:false`; `watch` worker hanya menyajikan salinan ke web statis/login. Belum: uji T-50/T-51/T-54 | AC99; T-50, T-51, T-54 |
| T94 | App worker: halaman Papan hanya-baca, umur data, keadaan kosong (AFD S22) | U113, U114, U115 | T93; T90 | maintainer | build 08-12 (`2e4b758`): Papan hanya-baca app worker dari `~/.sidekick/board.json` saja, kosong/tua/terpotong, sidebar D-42d, tanda otomatis di Riwayat; web worker ditandai `data-role="worker"` oleh `web_serve`. Belum: review desainer, T-50 | AC97, AC98; T-50 |
| T95 | Kontrak tim: skill tim di luar repo dan bagian `INSTALL-AGENT.md` (TRD U116) | U116 | T89; untuk bagian C2-nya T97 | maintainer | draft 07-12 (`dc1c2f2`): bagian 10 `INSTALL-AGENT.md`; aturan tim di skill tim `kerja-di-macbook` (luar repo). 08-12: cara baca laporan `stats` (teks + `.week` JSON) di skill dan bagian 10; format dipatok `cli/tests/c1.sh`. Belum: T-53 (satu job tiap bot) | T-53 (U116): skill terbaca semua bot; satu job tiap bot lewat `sidekick run` tercatat di `jobs.jsonl` |
| T96 | CLI: `week`, pasangan event per ID, interval terpangkas + kelompok aktif, atribusi overlap, retensi minimal 8 hari dan cakupan data (TRD U117, BSD §12.4) | U117 | T98 (`heavy.jsonl`) | maintainer | CLI selesai 07-12 (`d543424`): `stats` objek `week` + teks; retensi `jobs.jsonl` 8 hari. `heavyOverlapSeconds` selalu 0 karena T98 mengeluarkan proses job sebelum menjumlah kelompok (lihat catatan implementasi) | AC100; T-53 |
| T97 | CLI: `auto on\|off\|status`, shim berjalur mutlak + penanda `.on` atomik + pemulihan, `run --auto` memakai antrean `run`, `SIDEKICK_JOB`, `auto` di `jobs.jsonl`, validasi `auto.patterns`/`auto.projects` per proyek, gagal kirim tidak host; tanda otomatis di Riwayat app (TRD U118–U121) | U118, U119, U120, U121 | T89 | maintainer | CLI selesai 07-12 (`d543424`): `auto on\|off\|status`, shim sh berjalur mutlak, `.on` atomik terakhir, kunci, `run --auto` (antre, exit 4/1, tanpa host saat worker hidup), `SIDEKICK_JOB`, `auto` di `jobs.jsonl`. Belum: tanda otomatis di Riwayat app (T92/T94), T-52 | AC101–AC104; T-52 |
| T98 | CLI: pencatat kerja berat di `watch` (`ps` UID/PID/PPID/PGID), atribusi PID job host + turunannya, sampel berturut/kelompok aktif, `heavy[]`, validasi `heavy.*`, tiruan `ps` (TRD U122–U124) | U122, U123, U124 | T91 | maintainer | CLI selesai 07-12 (`bcbb12d`): `ps` UID/PID/PPID/PGID, PID `run`/job host + turunan dikeluarkan, sampel berturut, jeda/reuse memutus, `heavy.jsonl`, validasi `heavy.*`. Tanpa field `pid`/`pgid` baru di `state/running/`: PID yang sudah ada + turunan cukup. Belum: T-53 | AC105, AC106; T-53 |
| T99 | Uji nyata di dua Mac pemilik: TRD T-49 sampai T-54 (termasuk aktifkan `auto` sementara untuk T-52) | U110–U124 | T92, T94, T96, T97, T98 terpasang; izin pemilik per langkah | maintainer; hadir: **pemilik** untuk T-50 dan T-52 | berjalan 08-12 atas izin pemilik "gas T99" (11:19): Mac mini terpasang; T-49, T-53, T-54 lulus; T-50, T-51, T-52, T-55 menunggu MacBook Air terpasang build final + pemilik hadir | catatan per butir di luar repo |
| T101 | Web host: saklar worker (PRD K37, U125): `POST /action` `switch` di `server.rb`, saklar D-44 di blok Mesin `index.html` (revisi review B-20..B-27, 08-12) | U125 | K37; T92 | maintainer | build 08-12 (lokal, belum push): tes v14.sh +7 butir | `cli/tests/v14.sh` web switch (CSRF 403, on/off 200 + `state/switch`, log, 400 masukan buruk, 400 di worker, tombol tidak di halaman worker) |
| T102 | Temuan T99 T-53 (08-12): `ps` macOS menampilkan satu inti penuh 95–99,7%, tak pernah 100, jadi `yes` 7 menit tidak ditandai. Ambang dibaca 90% dari `heavy.cpuPct` (usul penyusun; PRD K36 Q69 "satu inti penuh" tetap) | U122, U124 | T98; T99 | maintainer | diperbaiki 08-12 (lokal) | `cli/tests/v14.sh` "T-53 one busy core at 95.7%"; uji ulang T-53 di Mac mini |
| T103 | Batas log per job (PRD K39, U127): `logcap` (perl bawaan macOS) menggantikan `tee -a` di `cmd_run` host dan worker; 50 MB lalu ekor 1 MB per aliran + penanda | U127 | K39; T99 T-53 | maintainer | build 08-12 (lokal, belum push) | v14.sh +4 butir AC108 (RED: log tak terpotong; GREEN 103/103); cli.sh penuh |
| T104 | Panduan HP (PRD K38, U126): `sidekick web url [--json]` (BSD §12.5), app baris Halaman HP + lembar QR (AFD S23, DBD D-45), README EN/ID bagian buka papan dari HP, `cli/README.md`, login.sub web D-45d | U126 | K38; D-45 | maintainer | build 08-12 (lokal, belum push): v14.sh +11 butir AC107, selftest QR, 17 tangkapan; `web url` nyata di Mac mini = `ready` (juga dengan PATH minimal) | AC107; selftest; T-55 saat T99 |
| T100 | Rilis v1.4.0 (C2 mati bawaan), penyelarasan worker, laporan kepatuhan minggu pertama | U110–U124 | T99 lulus; review desainer atas build (T90) | maintainer | belum mulai | `releases/latest` menjawab 1.4.0; worker berversi 1.4.0; keluaran `stats` minggu pertama |
| T105 | Selaraskan kandidat dengan kontrak: discovery dinamis dan dedup realpath DB, query baca-saja dengan jendela inklusif tanpa masa depan atau top-20, `sessions[]` hanya host, tautan asli opsional, tanpa sesi/metadata baru di salinan dan payload worker/publik | U128 | K40; PRD §43.9; TRD §19.9; BSD §12.7; AFD S24; DBD D-46 | maintainer; dokumen serial `t_c1900140`, implementasi `t_c84abc82` | Dokumentasi 09-12, implementasi 09-12. Selisih TRD §19.9 sudah ditutup di kode; fixture sintetis dan allow-list worker dipertahankan. Review Leo belum tersedia. Tidak ada push, rilis, atau pemasangan dari tugas ini. | AC109 / T-56.01 s.d. T-56.17: lulus di `cli/tests/v14.sh` (HOME dan DB sintetis, jam tetap); uji dua Mac dan build rilis belum |
| T108 | Sumber kuota `antigravity` (Google Cloud Code): kredensial `~/.gemini/oauth_creds.json`, POST `v1internal:retrieveUserQuota`, `buckets[]` → jendela per model, 403 = galat lisensi | U138 | PRD §43.11/AC118; BSD §9.2; TRD §15 claude/U138; IPD ini | maintainer | Kode 10-12; uji sintetis hijau; live belum (403 pada akun pemilik) | Dua butir tes U138 di `cli/tests/cli.sh`; `v14.sh`/`cli.sh` hijau |
| T107 | Papan lebar di web (empat kolom di atas 1000 px, tab tetap di HP) dan Segarkan app yang membaca ulang papan dan kuota (U132, U133) | U132–U133 | PRD §43.11/AC113–AC114; TRD §19.11; BSD §12.10; AFD S26; DBD D-49 | maintainer | Dokumentasi 10-12, kode 10-12; belum push, belum dipasang saat menulis | T-58.01/T-58.02 diukur di peramban (1280×900 dan 390×844); T-58.03/T-58.04/T-58.05 manual; `v14.sh` dan `cli.sh` hijau, `build.sh` selftest ok. U134 (umpan balik Segarkan) masuk build 16; U135 (satu tombol Segarkan) masuk build 17; U136 (aksi Alat pindah ke halaman) masuk build 18, 10-12 |
| T106 | Undo satu langkah (`sidekick update back` + tombol host), item login cadangan untuk build ad-hoc, ikon Dock dan pembukaan Ringkasan (U129–U131) | U129–U131 | PRD §43.10/AC110–AC112; TRD §19.10; BSD §12.8/§12.9; AFD S25; DBD D-47/D-48 | maintainer | Dokumentasi 10-12, menutup `f5f9419`+`ff50293` (U129/U130) dan `117e61c` (U131). Terpasang build 14; belum push. | T-57.01–T-57.02 lulus di `cli/tests/cli.sh`; T-57.03/T-57.04 dijalankan manual; T-57.05 (U130/U131 di dua Mac) belum |

Urutan usul penyusun: T91 → T93 dan T98 → T92 (butuh `heavy[]` dari T98) dan T94 (sesudah T90) → T97 → T96 →
T95 → T99 → T100. T97 tidak bergantung pada tampilan dan bisa jalan sejajar dengan T92/T94 setelah T91.

Catatan implementasi 07-12 (maintainer, branch `v14`, worktree `Sidekick-v14`; belum terpasang, belum push):
- Tes v1.4 di `cli/tests/v14.sh` (77 butir, ±3 menit) terpisah dari `cli/tests/cli.sh` (559 butir, ±7 menit, tetap
  hijau). Keduanya wajib lulus sebelum rilis. Menjalankan dua suite bersamaan di Mac yang sibuk memicu galat
  waktu-tunggu palsu di AC14/AC66; jalankan berurutan.
- Simpangan dari TRD U117/U122 (usul penyusun, perlu disetujui saat review): proses `run` dan job host beserta
  turunannya dikeluarkan SEBELUM kelompok dijumlah, jadi kelompok berat tidak pernah memuat waktu job dan
  `heavyOverlapSeconds` selalu 0. Ini membuang irisan beridentitas seperti TRD, tetapi di sumbernya.
- `auto.patterns` hanya menerima subset empat pola bawaan K36; pola lain lewat `auto.projects` per folder.
- T92/T94 menunggu arah desainer (T90, kartu t_0cda981b); T99/T100 menunggu izin pemilik per langkah.

### Pengujian v1.4
- Otomatis, di `cli/tests/cli.sh` dengan pola yang ada: AC95, AC96, AC99 sampai AC106 (AC101, AC102 lewat pola
  eksplisit dan antrean). Fungsi `ps` tiruan yang
  ada (`cli/tests/cli.sh:1073`) diperluas untuk kolom `uid`, `pid`, `ppid`, `pgid`, dan `%cpu`; program asli karangan
  ditaruh di PATH tes untuk shim, termasuk yang keluar 3 dan 4. Tiruan `ssh` yang ada dipakai untuk mengecek
  kiriman papan, pencabutan berkas di worker, dan ketiadaan variabel lingkungan (AC103).
- AC101 memakai tambahan `auto.projects` untuk `npm test`; proyek lain tetap lokal dan pola bawaan diuji
  sebelum opt-in (K36 Q70). Uji gagal on saat aktif, on/off bersamaan, symlink/argv/tty, pemulihan, shell lama.
- Antrean `run --auto`: penuh → antre, mulai sesudah bebas; expired → 4 + event end `expired` TANPA start;
  antrean 0 → 4 tanpa start/end. Gagal kirim/VPN worker hidup → 1, bukan host (K36 Q72).
- AC100: batas minggu, interval aktif/selesai, pasangan ID, overlap beridentitas (bukan waktu saja), penyebut
  nol, data hilang/retensi 8 hari; AC105: sampel berturut, PPID/turunan job dan reuse PID/PGID.
- Selftest app (`app/build.sh`): AC97, AC98, blok Mesin dan tanda berat dengan data demo. Web worker diuji
  terpisah di harness web yang ada: statis/login, hanya-baca, truncation, cache hilang dan UI lama dikosongkan.
- Tes otomatis tidak memakai jaringan luar, mengubah PATH pengguna, atau menulis `~/.sidekick` sungguhan;
  server uji loopback lokal boleh seperti tes web yang ada. Uji dua Mac T99 terpisah dan berizin.
- Uji nyata (T99): TRD §19.4. Urutannya T-54 dulu (campuran versi), lalu T-49, T-50, T-51, T-53, dan T-52
  terakhir karena mengubah PATH agen dan menyalakan `auto` sementara.
- `tools/check-private.sh` wajib exit 0 sebelum setiap push.

### Rilis dan jalan mundur v1.4
- Host diperbarui dulu, lalu worker lewat penyelarasan (R99). Sampai worker diselaraskan app-nya tidak punya
  halaman Papan; tidak ada galat (TRD §19.8).
- Yang berubah bagi pengguna begitu diperbarui, tanpa menyetel apa pun: blok Mesin di papan app dan web; Papan
  hanya-baca di app worker (dan halaman web worker bila `web.port` diisi), dengan judul kartu semua agen tersalin
  ke worker (mati: `board.toWorkers` false); tanda kerja berat di baris host (mati: `heavy.minutes` 0). Kirim
  otomatis TIDAK berubah sampai `auto on` (K36 Q68): sesudah update, perintah tanpa awalan tetap jalan di tempat.
- Perubahan perilaku yang disebut di catatan rilis: job otomatis yang cocok pola menunggu antrean saat slot penuh
  dan bisa keluar 4 tanpa menjalankan program; gagal kirim/VPN tidak otomatis memakai host; isi papan worker
  dan batas byte/kartunya; cache offline/downgrade belum tentu tercabut. Pola tes/build/e2e opt-in per proyek;
  `auto on` menanam jalur mutlak, interaktivitas tidak selalu terdeteksi, `auto off` tidak membatalkan job berjalan.
- Mundur ke 1.3.6, per mesin, berurutan: (1) di host `sidekick auto off`, selagi CLI 1.4 masih terpasang, lalu
  buang folder shim dari PATH agen; (2) tutup app, hapus `Sidekick.app`, kembalikan `Sidekick.app.old` ke nama
  itu, buka (jalan mundur v1.3.3; satu generasi). Kalau langkah (1) terlewat: hapus `~/.sidekick/shims/.on`
  dengan tangan. Kunci `auto`, `heavy`, dan `board.toWorkers` boleh tetap di config: 1.3.6 mengabaikannya.
  Bila data papan harus dicabut, matikan `board.toWorkers` selagi host 1.4 masih ada, pastikan cache dan salinan
  web terhapus di tiap worker terjangkau; worker offline dibersihkan tangan sebelum dipakai lagi sesudah downgrade.
  `~/.sidekick/board.json` di worker, `state/heavy/`, `state/heavy.jsonl`, dan `state/board-*` boleh dihapus.
- Catatan rilis menyebut: blok Mesin; Papan di worker dan apa yang disalin ke sana; kirim otomatis sebagai opt-in
  dengan pengecualian dan risikonya (layanan dan lingkungan host tidak ikut); tanda kerja berat dan bahwa tidak
  ada proses yang dihentikan.
- Rilis menurut wewenang PRD §34: sesudah tes lulus dan saat CI kosong.

### Perkiraan v1.4 (penyusun, belum dikunci)
T89 6 · T91 4 · T92 8 · T93 4 · T94 6 · T95 2 · T96 3 · T97 9 · T98 6 · T99 5 · T100 1 = **±54 jam** kerja
maintainer, di luar waktu desainer (T90) dan perbaikan temuan review. Angka T92 dan T94 dibuat sebelum arah
desainer ada. T99 butuh pemilik hadir untuk T-50 dan T-52. Angka naik dari ±49 karena K36 dan penutupan konflik
5–12 menambah kerja nyata: batas ukuran/pencabutan papan worker, pemulihan shim, semantik `week`, dan kolom `ps`.
Ini estimasi awal Run 2b, bukan estimasi baru yang disahkan audit: opt-in per proyek, batas waktu kiriman,
retensi/atribusi interval dan jalur web worker yang diperjelas audit harus dihitung ulang sebelum jadwal dikunci.

## v1.4.3 (15-12): sub-agent di kartu induk, tugas T109 (PRD K41)
| ID | Tugas | Kebutuhan | Status |
|---|---|---|---|
| T109 | `src_hermes_chat` menghitung sub-agent aktif ke kartu induk (`subs`), allow-list worker, label app (`Board.swift`, `strings-id.py`) dan web (`index.html`), tes AC119 | U141 | selesai 15-12 |

### Pengujian v1.4.3
- `cli/tests/cli.sh`: AC119 lulus (fixture induk diam + tiga sub-agent).
- Live 15-12 12:01 WITA, `board --json` pada data nyata host: 1.4.2 = bot yang sedang mendelegasikan tidak punya
  kartu; 1.4.3 = kartu chat induknya `working`, `subs` 8.
- `app/build.sh`: `selftest ok`, terjemahan id lengkap. Halaman web: `node --check` atas skripnya.

### Rilis dan jalan mundur v1.4.3
- Rilis: `Info.plist` 1.4.3 build 24, `VERSION` CLI 1.4.3, `tools/release.sh`, tag `v1.4.3`, GitHub release.
- Jalan mundur: `sidekick update back` (U129) ke 1.4.2, atau pasang aset rilis v1.4.2. Tidak ada state atau config
  yang berubah, jadi kembali tidak perlu migrasi.

## v1.4.4 (15-12): sub-agent omp dan worker Kanban, tugas T110 (PRD K42)
| ID | Tugas | Kebutuhan | Status |
|---|---|---|---|
| T110 | `omp_subs` + `src_omp`, serah hitungan ke kartu Orca dan pengecualian diam di `board_json`, `kanban_subs` + `src_hermes_kanban`, tes AC120/AC121, tes kunci MCP | U142, U143 | selesai 15-12 |

### Pengujian v1.4.4
- `cli/tests/cli.sh`: AC120 dan AC121 lulus; suite lengkap lulus (lihat catatan rilis di folder job).
- Data nyata 15-12 (baca-saja): pemetaan id tugas Kanban cocok untuk 9/9 sesi worker historis (16 sub-agent).
  Saat rilis tidak ada omp atau worker Kanban yang sedang memakai sub-agent, jadi bukti tampil live belum ada.

### Rilis dan jalan mundur v1.4.4
- Sama dengan v1.4.3: `Info.plist` 1.4.4 build 25, `VERSION` 1.4.4, tag `v1.4.4`. Jalan mundur `sidekick update back`.

## v1.4.5 (17-12): clean tidak gagal karena `brew cleanup`, tugas T111 (PRD K43)
| ID | Tugas | Kebutuhan | Status |
|---|---|---|---|
| T111 | `own` di `CLEAN_SH` melewati owner command tanpa path; tes AC122; versi 1.4.5 build 26 | U144 | selesai 17-12 |

### Pengujian v1.4.5
- `cli/tests/cli.sh`: AC122 lulus; suite lengkap lulus (lihat catatan rilis di folder job).
- Bukti asal: log Mole MacBook 17-12 14:26 mencatat `REMOVED brew cleanup (owner command: 15.3MB)` pada sesi clean
  yang berakhir exit 1 di Sidekick padahal `mo clean` selesai (117 item, 1,35 GB).

### Rilis dan jalan mundur v1.4.5
- Sama dengan v1.4.4: `Info.plist` 1.4.5 build 26, `VERSION` 1.4.5, tag `v1.4.5`. Jalan mundur `sidekick update back`.

## Belum dirilis (28-12): pembersih worker dan disk penuh (PRD §47)
| ID | Tugas | Kebutuhan | Status |
|---|---|---|---|
| T112 | `CLEAN_SH` (spasi, 3 putaran), `WORK_SH`, butir `clean` di `warn[]`, `run.minDiskGB`, teks app dua bahasa, tes AC123–AC126 | U145–U148 | kode dan tes selesai 28-12; ditinjau lewat PR |
| T113 | `ui::fresh`, `put_next`, `rust/app/tools/memory.sh` (AC127) | U149 | kode selesai 28-12; ditinjau lewat PR |

### Pengujian
- 28-12: dijalankan pada `23888fb`, 9 dari 11 tes `rust/tests/clean.rs` dan kedua tes disk di `rust/tests/run.rs`
  gagal; di cabang ini semuanya lulus. Dua yang lulus di `23888fb`
  (`a_sync_exclude_pattern_or_path_removes_nothing`, `a_slot_used_today_stays_however_old_the_project_is`) menjaga
  penghapusan folder, yang belum ada di sana; keduanya gagal pada versi awal cabang ini.
- 28-12, `cli.sh` dan spec dibandingkan dengan `23888fb` di Mac yang sama: tidak ada FAIL baru. Jumlahnya bergantung
  pada Mac: 8 FAIL di satu Mac (daftar `rust/DECISIONS.md`), 16 di Mac lain, ditambah kasus spec
  `c1-quota-worker-excluded`; semuanya juga gagal di `23888fb` di Mac itu. `v14.sh`: 3 FAIL, sama dengan daftar
  `rust/DECISIONS.md`. Kalau sisa disk Mac di bawah 15 GB, `cli.sh` menambah 5 FAIL di bagian antrean (U148 membaca
  `df` asli).
- 28-12, AC127: `memory.sh` gagal di `23888fb` dan lulus dengan T113. Uji papan aktif 3 jam: 82 MB di awal, 131 MB di
  menit 120, 105 MB di akhir. Naik di dua jam pertama dan berhenti di jam ketiga; lebih lama dari itu belum diuji.

### Rilis dan jalan mundur
- Nomor versi belum dinaikkan. Jalan mundur `sidekick update back`; `run.minDiskGB: 0` mematikan batas disk saja.
