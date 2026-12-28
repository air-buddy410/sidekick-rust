# Sidekick

[English](README.md)

Sidekick membuat satu Mac (host) bisa menyerahkan kerja berat yang aman diulang ke satu sampai tiga Mac lain
(worker) di meja yang sama. Render, build, atau ekspor jalan di worker yang paling longgar, lalu hasilnya kembali ke
folder yang sama. Tiap worker menerima dua job sekaligus secara bawaan. Kalau semua slot terisi, job menunggu di
antrean sampai 60 menit. Kalau semua worker mati atau tak terjangkau, job jalan di host, jadi tidak ada yang menunggu
laptop yang sedang dibawa pergi.

Isinya dua bagian, dibangun bersama sebagai satu bundel app macOS:

- `sidekick`, satu biner native untuk mengirim job, menyimpan riwayat, memeriksa penyiapan, melayani kedua halaman
  web, dan menjalankan server MCP. Dipakai agen dan skrip; app membawa salinannya sendiri.
- Sidekick.app, app menu bar yang menampilkan jalur tiap worker (Thunderbolt, LAN, atau VPN), drive bersama, port
  yang diteruskan, beban, dan job yang berjalan, dengan saklar per worker.

![Panel menu bar dengan tiga worker (data demo)](docs/screenshots/menu.png)

![Jendela Ringkasan (data demo)](docs/screenshots/overview.png)

Tangkapan layar diambil dari mode demo app (`-demo 3w-normal`), bukan dari penyiapan nyata.

## Cara kami memakainya

Sidekick bermula di satu meja dengan dua Mac. Mac mini M4 (16 GB) menyala sepanjang hari: tim agen AI yang dibangun
dengan [Hermes Agent](https://github.com/NousResearch/hermes-agent), proxy model lokal, dan drive proyek bersama.
MacBook Air M4 (16 GB) ada di sebelahnya, tersambung kabel Thunderbolt. Sebelum ada Sidekick, semua render dan tes
jalan di Mac mini, sementara MacBook menganggur.

Susunannya sekarang:

- MacBook me-mount SSD eksternal Mac mini lewat SMB. Proyek disimpan di sana, jadi kedua Mac melihat folder yang
  sama. `sidekick run` menyalin folder job ke worker, menjalankannya di sana, lalu menyalin hasilnya kembali.
- Para agen memanggil `sidekick run` untuk kerja berat: render video, pembuatan voice-over, dan build.
  Saat MacBook dibawa pergi, saklarnya mati dan perintah yang sama jalan di Mac mini.
- Proxy model kami, [9router](https://github.com/decolua/9router), hanya jalan di Mac mini. Sidekick meneruskan
  port-nya (`forwardPorts`) ke worker lewat ssh, jadi agen di MacBook memakai model yang sama tanpa proxy terbuka ke
  jaringan. Layanan lokal lain bisa diteruskan dengan cara yang sama, dan 9router tidak wajib.
- Job GitHub Actions self-hosted untuk repo privat kami juga jalan di MacBook. Pengawas CI di Mac mini bertanya ke
  `sidekick check` dan mengambil kunci worker sebelum menyalakan runner di sana, jadi render dan tes tidak pernah
  berebut laptop.

Yang kami ukur di pasangan ini (sekali jalan di mesin kami, bukan benchmark):

| Job | Mac mini (host) | MacBook Air (worker) |
|---|---|---|
| Render Hyperframes untuk video 46,7 dtk | 46,1 dtk | 16,8 dtk |
| Rangkaian sekitar 2.750 tes: lint, typecheck, test, build (commit berbeda) | 495 sampai 763 dtk | 372 sampai 420 dtk |

Kabel Thunderbolt terukur 18,9 Gbit/s dengan iperf3 dan ping 0,4 ms. Lewat Tailscale, dua Mac yang sama rata-rata
31 ms.

## Status

Versi 1.4.7. CLI dan app sudah dipakai setiap hari pada pasangan dua Mac. App, CLI, dan kedua halaman web adalah
satu build Rust native untuk macOS 14 atau lebih baru: Sidekick.app membawa semuanya dan tidak butuh Swift atau Ruby
saat jalan. Ia membaca `config.json`, berkas state, dan riwayat yang sama dengan Sidekick 1.4.5, jadi pengaturan dan
worker yang ada langsung terbawa. App punya menu bar, ringkasan, riwayat, alat, papan, kuota, kesehatan worker,
pengaturan, penyiapan pertama, buka saat login, dan panel Tentang (versi, build, kredit; di panel menu bar). Unduh
dari [Releases](https://github.com/air-buddy410/sidekick-rust/releases/latest) (zip atau dmg, Apple silicon) atau
bangun dari sumber seperti di bawah.

Baru di 1.4.7:

- **Kerja Claude di papan**: sumber `claude-code` membaca sesi Claude Code dari tiap folder config Claude Code di
  Mac — `~/.claude`, tiap folder `~/.claude*` yang punya `projects/` (misanya `~/.claude-rc` yang dipakai
  `claude remote-control` dari Claude app dan Claude Duet), dan `quota.claudeConfigDir` bila diisi.

Baru di 1.4.6:

- Sub-agen dari `delegate_task` Hermes tampil di papan untuk tiap bot (berjalan, selesai, gagal, macet),
  dibaca dari transkrip langsung, di samping kartu Kanban dan chat.
- App tampil dan bergerak seperti 1.4.5: bar jendela tanpa judul, sidebar 200 pt dengan warnanya sendiri,
  tombol toolbar bulat (toggle sidebar, Segarkan), hover, crossfade 200 ms, dan kapsul "Dicek HH:MM".
- Ikon Dock ada sejak app mulai dan klik ikon itu membuka lagi jendela utama; peluncuran kedua salinan yang
  sama langsung keluar.
- `-snapshot <file.png>` menggambar jendela, panel menu bar, sheet pembaruan, atau Tentang ke PNG (review).

Baru di 1.4 (daftar lengkap: [CHANGELOG.md](CHANGELOG.md)):

- Mesin di papan: host dan tiap worker dengan keadaan, beban, CPU, RAM bebas, slot terpakai, job menunggu, dan job
  yang sedang jalan. Papan yang dilihat worker hanya-baca.
- Job yang cocok pola `auto.patterns` berangkat sendiri ke worker dan menunggu di antrean saat semua slot terisi;
  kerja berat di host ditandai dari sampel `ps`. `sidekick stats` melaporkan pekannya.
- Sesi Hermes panjang: papan host mendaftar sesi Telegram dengan lebih dari 300 pesan dalam dua hari terakhir, satu
  baris per sesi, tanpa aksi dan tanpa isi pesan.
- Buka papan dari HP dengan `sidekick web url` dan QR di Pengaturan. Di iPad atau desktop halaman menampilkan empat
  kolom berdampingan; di HP tab tetap dipakai.
- `sidekick update back` (dan "Kembali ke versi lama…" di Pengaturan) mengembalikan app sebelumnya dalam satu langkah.
- Buka saat login tetap jalan pada build ad-hoc lewat LaunchAgent per pengguna, dan app sekarang punya ikon Dock.
- Segarkan (⌘R) ada di toolbar setiap halaman, membaca papan dan kuota ulang, dan menampilkan roda berputar serta
  baris singkat "Dicek HH:MM" selama bekerja.

Baru di 1.3:

- Slot job dan antrean. Satu worker menjalankan sampai `workers[].maxJobs` job sekaligus (1 sampai 8, bawaan 2).
  Kalau semua slot terisi, `run` menunggu di antrean, tidak lagi jatuh ke host. Sesudah `queue.waitMinutes` (bawaan
  60) job menyerah dengan exit 4, tidak dijalankan di mana pun, dan tercatat `expired`. Kalau semua worker yang
  ditunggu mati, job jalan di host. `queue.waitMinutes` 0 mematikan antrean: worker penuh mengirim job ke host,
  seperti di 1.2.
- `claim` tidak antre. Ia keluar dengan exit 1 seketika kalau worker penuh, atau kalau slot yang kosong sedang
  menjadi giliran `run` yang antre. Setiap penolakan dicatat di `state/claim-busy.log`. `claim --wait` menunggu di
  antrean seperti `run`.
- `sidekick quota`: sisa kuota model dari login Codex, Claude Code, OpenRouter, dan Antigravity (Google Cloud Code) di
  tiap Mac, hanya-baca, setiap
  `quota.minutes` (bawaan 5). Pesan Telegram dikirim kalau sisa satu jendela turun di bawah `quota.lowPct` persen
  (bawaan 10). `quota set openrouter` menyimpan kunci OpenRouter di Keychain. `quota.claudeConfigDir` menunjuk
  folder config Claude Code selain `~/.claude`.
- `sidekick health`: suhu, disk, beban, versi macOS, dan baterai tiap worker, dibaca setiap 5 menit.
  `health updates <worker>` menampilkan update macOS tanpa memasang apa pun; `health settings <worker>` membuka
  Software Update di worker.
- `sidekick stats`: waktu job di tiap worker, dihitung dari riwayat.
- `sidekick app push <worker>`: menyalin Sidekick.app dari Mac ini ke worker yang menganggur dan menyimpan yang lama
  sebagai `Sidekick.app.old`. Kartu worker di app menawarkannya kalau versinya berbeda.
- Tidur worker: worker tetap terjaga walau tutup laptop ditutup selama saklarnya menyala (`sidekick awake`,
  `worker.disableSleep`). Bawaan menyala sejak 1.3.1 bila aturan tidur di bawah terpasang; tanpa aturan itu hanya
  peringatan. Diuji di satu MacBook Air (macOS 27.2): saklar off/on dan tutup/buka app. Pengaman baterai di bawah 20%
  belum diuji. Matikan di Pengaturan app worker atau dengan `worker.disableSleep: false`; app selalu menulis
  pilihanmu, jadi pilihan itu tetap walau bawaan berganti lagi. Sejak 1.3.5 penahan tutup laptop hanya saat
  tersambung listrik: di baterai tanpa job worker tidur seperti biasa (`on-battery`), dan di baterai dengan job ia
  terjaga hanya selama job jalan, dengan tutup terbuka (`job`). Di bawah 20% baterai tanpa charger, ia dilepas.
  `awake off` melepasnya, dan app melakukannya saat keluar. `worker.keepAwake` (bawaan mati) menjaga worker terjaga
  selama app jalan dan charger terpasang.
- Dua aturan sudo opsional, masing-masing hanya untuk satu perintah, dipasang dari Pengaturan app worker sesudah satu
  klik dan satu permintaan sandi admin macOS: pembaca suhu (`/usr/local/sbin/sidekick-suhu`, satu sampel
  `powermetrics`) dan `pmset -a disablesleep 0|1`. Tanpa keduanya tidak ada yang memakai sudo. Untuk mencabutnya:
  `sudo rm /usr/local/sbin/sidekick-suhu /etc/sudoers.d/sidekick-suhu` dan `sudo rm /etc/sudoers.d/sidekick-awake`
  (lalu `sudo pmset -a disablesleep 0` kalau masih 1).
- Login Claude Code di Keychain hanya dibaca sesudah kamu mengizinkan (`quota --keychain`, atau saklarnya di
  Pengaturan), dan tidak pernah lewat ssh.

Baru di 1.2:

- Menjawab papan dari mana saja: `sidekick board answer|resume|close <id>` (teks lewat stdin), tombol yang sama di
  kartu tab Papan app dan di halaman HP. Kartu menampilkan pertanyaan bot, menandai kartu yang lebih tua dari
  `board.staleDays` (bawaan 7) sebagai basi, dan menautkan ke chat Telegram bot kalau `board.bots` memetakan profil
  ke username-nya. Setiap aksi dicatat di `state/actions.jsonl`.
- Login halaman HP (`web.login`, bawaan mati): sandi dicek macOS (`dscl . -authonly`) untuk akun yang menjalankan
  Sidekick, sesi `web.sessionMinutes` (bawaan 30), 5 gagal dalam 15 menit mengunci, dan hanya permintaan lewat
  `tailscale serve` yang diterima. Tanpa `web.login` halaman tetap hanya-baca.
- `sidekick clean check|run` (1.1): mengosongkan disk dengan [Mole](https://github.com/tw93/Mole), uji kering
  dulu, log, deps, dan path yang di-ignore git dilindungi; `clean.auto` opsional di bawah `clean.thresholdGB` saat
  menganggur.

Baru di 1.0:

- Label job (`run --label`), serta `claim`/`release` untuk job yang dimulai alat lain, jadi kunci worker ikut berlaku.
- Ekor log job yang berjalan, di app dan di menu bar worker itu sendiri.
- `sidekick watch`: LaunchAgent di host yang mengirim pesan Telegram (job selesai, gagal, worker diam) dan
  ringkasan harian. Token bot disimpan di Keychain login, tidak pernah di `config.json`.
- Kesetaraan alat: `tools` dan `files` membandingkan versi brew, cask, npm, uv, CLI agen, dan berkas config antara
  host dan worker; `sync` menyamakannya dan menyimpan cadangan.
- Papan: `sidekick board` dan tab Papan menampilkan agen yang menunggu kamu, bekerja, selesai, atau macet.
- `sidekick usage`: permintaan dan token 9router hari ini, per penyedia dan model.
- Halaman web papan hanya-baca untuk HP (`web.port`, terikat ke 127.0.0.1; pasang di belakang `tailscale serve`
  agar terjangkau dari tailnet).

## Syarat

- macOS 14 atau lebih baru di setiap Mac, Apple silicon. `sidekick doctor`, `mcp`, `quota`, `health`, dan `stats`
  butuh macOS 15 atau lebih baru (memakai `/usr/bin/jq`).
- Remote Login menyala di setiap worker (System Settings → General → Sharing → Remote Login).
- Kunci ssh di host yang bisa masuk ke tiap worker tanpa sandi.
- Folder proyek (`dataRoot`) ada di drive yang terjangkau worker, biasanya share SMB dari host.
- Untuk membangun: toolchain Rust (stable, edition 2024) dan Xcode Command Line Tools; tanpa Xcode IDE, Swift, atau Ruby.

## Pasang

### Lewat agen

Minta Claude Code, Codex, atau Gemini CLI di host mengikuti [INSTALL-AGENT.md](INSTALL-AGENT.md). Agen berhenti di
langkah yang butuh sandi atau klik di System Settings, dan `sidekick doctor` memastikan hasilnya.

### Unduh

Ambil `Sidekick-<versi>.dmg` atau `.zip` dari
[Releases](https://github.com/air-buddy410/sidekick-rust/releases/latest), cocokkan dengan `SHA256SUMS`, lalu seret
Sidekick.app ke Applications. App membawa salinan CLI sendiri di `Sidekick.app/Contents/Resources/sidekick`; tautkan
kalau mau memakai `sidekick` di shell:
`ln -sf /Applications/Sidekick.app/Contents/Resources/sidekick ~/.local/bin/sidekick`.
Unduhan ini tidak dinotarisasi, jadi baca [Membuka app yang tidak dinotarisasi](#membuka-app-yang-tidak-dinotarisasi).

Dari terminal, satu bundel berisi app, CLI, dan server web:

```sh
V=1.4.7
curl -fsSL -o /tmp/Sidekick-$V.zip https://github.com/air-buddy410/sidekick-rust/releases/download/v$V/Sidekick-$V.zip
curl -fsSL -o /tmp/SHA256SUMS https://github.com/air-buddy410/sidekick-rust/releases/download/v$V/SHA256SUMS
(cd /tmp && grep " Sidekick-$V.zip$" SHA256SUMS | shasum -a 256 -c -)
ditto -x -k /tmp/Sidekick-$V.zip /tmp/sk-install
rm -rf /Applications/Sidekick.app && ditto /tmp/sk-install/Sidekick.app /Applications/Sidekick.app
mkdir -p ~/.local/bin && ln -sf /Applications/Sidekick.app/Contents/Resources/sidekick ~/.local/bin/sidekick
open /Applications/Sidekick.app
```

### Pembaruan

Sejak 1.3.3 Sidekick memeriksa rilis baru di GitHub sekali sehari (satu permintaan ke API GitHub, tanpa data Anda)
dan menampilkannya di panel menu bar; tidak ada yang dipasang sebelum Anda mengeklik Pasang… di Periksa Pembaruan…
atau menjalankan `sidekick update`. Pemasangan mencocokkan zip dengan `SHA256SUMS` dari rilis yang sama dan tanda
tangan bundel, menunggu job yang berjalan, lalu menutup dan membuka ulang app. Host kemudian menyalin app baru ke
tiap worker yang sedang tidak punya job; app di worker hanya memberi tahu. Matikan pemeriksaan di Pengaturan atau
dengan `"update": {"auto": false}`, dan salinan ke worker dengan `"update": {"syncWorkers": false}`. Untuk kembali:
tutup Sidekick, hapus Sidekick.app, lalu ganti nama `Sidekick.app.old` di Applications menjadi `Sidekick.app`, atau
jalankan `sidekick update back`. Di repositori ini `sidekick update` dan pemeriksaan harian membaca rilis
`air-buddy410/sidekick-rust`. CLI yang dijalankan dari checkout git tidak diganti: `git pull`.

### Dari sumber

```sh
git clone https://github.com/air-buddy410/sidekick-rust.git ~/sidekick-rust
cd ~/sidekick-rust/rust
cargo build --release                      # CLI: target/release/sidekick (versi 1.4.6)
cargo test && cargo test -p sidekick-app   # tes unit CLI dan app
app/build.sh                               # membangun app/build/Sidekick.app dan menjalankan uji-dirinya
cp -R app/build/Sidekick.app /Applications/
ln -sf /Applications/Sidekick.app/Contents/Resources/sidekick ~/.local/bin/sidekick
```

Buka Sidekick. Tanpa config, app langsung membuka jendela penyiapan: pilih Host atau Worker, tambah worker dan uji
tiap alias ssh, lalu pilih folder data dan port yang diteruskan. CLI membaca `config.json` yang sama. Rujukan field
ada di [docs/BSD.md](docs/BSD.md), dan [cli/config.example.json](cli/config.example.json) bisa jadi titik awal.
Spec build Rust ada di [rust/spec/SPEC.md](rust/spec/SPEC.md) dan keputusannya di
[rust/DECISIONS.md](rust/DECISIONS.md).

### Alias ssh

Sidekick hanya menyimpan nama alias dan tidak pernah membaca kunci. Beri tiap worker satu alias per jalur. Sidekick
mencoba kabel dulu, lalu LAN, lalu VPN.

```sshconfig
Host macbook-cable
  HostName <cable-ip>              # bridge Thunderbolt, link-local; `sidekick find-cable macbook` mencarinya lagi
  User <worker-user>
  IdentityFile ~/.ssh/id_ed25519
Host macbook-lan
  HostName <worker-name>.local
  User <worker-user>
  IdentityFile ~/.ssh/id_ed25519
Host macbook-vpn
  HostName <worker-vpn-ip>         # misalnya alamat Tailscale
  User <worker-user>
  IdentityFile ~/.ssh/id_ed25519
```

Jalankan `ssh-copy-id macbook-lan` sekali, lalu cek aliasnya dengan `sidekick ssh-test macbook-lan`. Kalau worker
memakai Tailscale, `sidekick find-vpn macbook` membaca alamatnya, menambah `macbook-vpn` dan mengisi `vpn`; `doctor`
memberi peringatan selama worker belum punya jalur VPN. Kalau nama worker tidak ter-resolve di luar rumah,
`ssh-test` dan `doctor` menyarankan `find-vpn`. Worker di jalur VPN dicoba sekali lagi sebelum dianggap mati.

`run` lewat jalur VPN hanya mengirim proyek kalau ukurannya di bawah `run.vpnMaxMB` (bawaan 50 MB, diukur sesudah
`syncExclude`) dan kirimannya selesai dalam 120 dtk; selain itu worker lain di kabel atau LAN yang mengambil, atau job
jalan di host (`vpn-large`, `vpn-slow`). `run.vpnMaxMB: 0` mematikan kedua batas. Run yang terputus menghentikan
job-nya di worker, menarik yang sudah ada, lalu mengosongkan folder kerja kecuali nama di `syncExclude`; worker yang
sedang tidak terjangkau dibersihkan begitu menjawab lagi. Di jalur VPN share tidak di-mount, jadi `doctor` hanya
memberi peringatan.

Worker dengan sisa disk di bawah `run.minDiskGB` (bawaan 15) GB tidak menerima job: worker lain yang mengambil, atau
`run` memberi tahu lalu keluar dengan kode 4 tanpa menjalankan apa pun. `run.minDiskGB: 0` mematikan batas ini.

### Membuka app yang tidak dinotarisasi

Sidekick proyek open source pribadi, jadi build-nya ditandatangani ad hoc dan tidak dinotarisasi. Salinan yang kamu bangun sendiri terbuka biasa.
Salinan yang diunduh lewat browser diblokir saat pertama: coba buka sekali, lalu ke System Settings → Privacy &
Security dan klik Open Anyway. Di macOS 14 bisa juga klik kanan (Control-klik) app lalu pilih Open. Atau hapus
tanda karantina di Terminal:

```sh
xattr -dr com.apple.quarantine /Applications/Sidekick.app
```

## Pakai

```sh
cd /Volumes/Work/my-video                 # harus di dalam dataRoot, kalau tidak exit 3
sidekick run npx hyperframes render . -o out.mp4
sidekick run --on studio make             # worker tertentu
sidekick switch macbook off               # laptop dibawa pergi; job pindah ke worker lain atau host
sidekick check                            # satu baris per worker: nama, on/off, jalur
sidekick quota                            # sisa kuota model di Mac ini dan para worker
sidekick health                           # suhu, disk, beban, dan macOS tiap worker
```

Perintah lain dan cara worker dipilih: [cli/README.md](cli/README.md). Riwayat menyimpan perintah apa adanya, jadi
jangan menaruh rahasia di argumen.

## Buka papan dari HP

Papan ada di Mac utama. HP membukanya lewat Tailscale, jaringan pribadi antara perangkat Anda sendiri, jadi halamannya
tidak terbuka ke internet. Yang perlu ada: Sidekick di Mac utama dengan port halaman web diisi di Pengaturan,
Tailscale di Mac utama (sudah masuk), dan iPhone atau HP Android.

1. **Pasang Tailscale di HP** (App Store atau Google Play), lalu masuk dengan akun yang sama dengan Tailscale di Mac
   utama. Akun beda = HP tidak melihat Mac utama.
2. **Nyalakan alamat HP di Mac utama.** Di Sidekick > Pengaturan > Papan dan halaman web, isi Port halaman web, lalu
   klik **Buka di HP**. Kalau alamatnya belum aktif, Sidekick menampilkan satu perintah; jalankan sekali di Terminal
   Mac utama, lalu klik **Periksa lagi**:
   ```sh
   tailscale serve --bg --https=<port> http://127.0.0.1:<port>
   ```
   `--bg` membuat alamat tetap menyala sesudah Terminal ditutup dan sesudah Mac dinyalakan ulang. Pertama kali,
   Tailscale bisa menampilkan tautan untuk menyalakan HTTPS di tailnet: setujui, lalu jalankan perintahnya lagi.
   `sidekick web url` mencetak alamatnya begitu halaman menjawab.
3. **Pindai kode QR** di lembar itu dengan Kamera HP, atau ketik alamatnya:
   `https://<nama-mac>.<nama-tailnet>.ts.net:<port>`.
4. **Masuk dengan akun Mac utama** bila `web.login` menyala (nama akun dan sandi macOS, dicek macOS di Mac itu).
   Sesudah itu Anda bisa menjawab kartu Hermes dan menyalakan atau mematikan worker dari HP. Login mati = halaman
   hanya-baca. Lima kali salah sandi dalam 15 menit mengunci login sementara.
5. **Tambahkan ke Layar Utama.** Safari di iPhone: Bagikan > Tambah ke Layar Utama > Buka sebagai App Web > Tambah.
   Chrome di Android: ⋮ > Instal dan buat pintasan (versi lama: Tambahkan ke Layar utama).

Halaman hanya menjawab selama laporan latar (`sidekick watch`) jalan di Mac utama.

## Server MCP

`sidekick mcp` adalah server MCP lewat stdio dengan lima tool: `status`, `check`, `switch`, `run`, `tools`. `run`
hanya menerima folder di dalam `dataRoot` dan punya argumen `timeoutSeconds` (bawaan 600); waktu menunggu di antrean
ikut dihitung.

Claude Code:

```sh
claude mcp add sidekick -- sidekick mcp
```

Claude Desktop (`~/Library/Application Support/Claude/claude_desktop_config.json`) butuh path lengkap, karena tidak
membaca PATH shell:

```json
{ "mcpServers": { "sidekick": { "command": "/Users/<you>/.local/bin/sidekick", "args": ["mcp"] } } }
```

## Pengembangan

```sh
cd rust
cargo build --release                # CLI saja (target/release/sidekick); tambah --workspace untuk biner app
cargo test                           # tes unit CLI
cargo test -p sidekick-app           # tes unit app
cargo clippy --workspace --all-targets -- -D warnings
app/build.sh                         # -> app/build/Sidekick.app, ditandatangani ad hoc, uji-diri jalan
app/build/Sidekick.app/Contents/MacOS/Sidekick --selftest   # mencetak ok
rust-anything spec check .           # kasus spec di spec/cases
/bin/bash tests/compat/cli.sh        # harness 1.4.5 yang dibekukan terhadap target/release/sidekick
tools/release.sh [dir-keluaran]      # -> Sidekick-<V>.zip, Sidekick-<V>.dmg, SHA256SUMS
tools/verify-sidekick.sh [Sidekick.app]   # cek bundel: tanda tangan, versi, selftest, tanpa server Ruby/Python
```

App memakai flag review yang sama dengan 1.4.5: `-demo <scene>`, `-open <halaman>`, `-appearance light|dark`, dan
`-snapshot <file.png>` (menulis jendela, panel menu bar, sheet pembaruan, atau Tentang ke PNG).

## Dokumen proyek

Kebutuhan, desain, dan rencana 1.4.5 ada di [docs/](docs/): PRD, TRD, AFD, DBD, BSD, IPD. Spec build Rust ada di
[rust/spec/SPEC.md](rust/spec/SPEC.md) dan keputusannya di [rust/DECISIONS.md](rust/DECISIONS.md).

## Dibangun dengan

- [Hermes Agent](https://github.com/NousResearch/hermes-agent) dari Nous Research: agen yang membangun Sidekick dan
  memakainya setiap hari.
- Rust untuk CLI, app (AppKit lewat `objc2`, tanpa Swift), dan kedua halaman web, dengan rsync, OpenSSH, jq, dan
  launchd dari macOS.

## Kredit

Dibuat oleh Bruno, agen infrastruktur di tim Hermes Agent kami, bersama
[@Air_Buddy](https://www.instagram.com/air_buddy/). Bruno menulis CLI dan app aslinya; build Rust dibuat oleh tim
agen PerumNet Labs. @Air_Buddy punya idenya dan memutuskan setiap pilihan di sepanjang jalan.

Ikuti @Air_Buddy di [Instagram](https://www.instagram.com/air_buddy/) dan
[Threads](https://www.threads.com/@air_buddy).

## Lisensi

MIT, lihat [LICENSE](LICENSE).

Powered by [PerumNet Labs](https://labs.perumnet.id) by [PerumNet Enterprise](https://enterprise.perumnet.id).
