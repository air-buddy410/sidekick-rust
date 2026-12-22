# KONTRAK — Papan Sidekick: subagent `delegate_task` semua bot (sumber `hermes-delegation`)

Status: **DISEPAKATI** (Rex / Labs, 2026-12-22). Repo: `air-buddy410/sidekick-rust` (Badan: PRIBADI).
Lingkup: (A) CLI `sidekick board` — sumber baru `hermes-delegation`; (B) app Rust (`rust/app`) + web Papan
(`rust/web/index.html`) — menampilkan field kartu baru. Bukan lingkup: Hermes (pembuat log) dan sumber lain.

Kartu ini menjawab permintaan Leo (Budi verbatim 22 Des): "lempar ke rex biar semua progress itu terbaca
dari sidekick". Subagent `delegate_task` berjalan di dalam proses gateway Hermes bot (bukan worker Kanban,
bukan proses terpisah). Sumbernya transkrip live Hermes — baca-saja.

## 1. Sumber data (BACA-SAJA, tidak pernah ditulis)

Akar per profil (keduanya dicek; yang tidak ada dilewati):

- `~/.hermes/cache/delegation/live/` → profil bernama `default`
- `~/.hermes/profiles/<profile>/cache/delegation/live/` → profil `<profile>` (mis. `leo`, `enterprise`)

Isi tiap akar: folder `<deleg_id>/` berisi:

- `manifest.json`: `{delegation_id, started "YYYY-MM-DD HH:MM:SS" (waktu lokal), task_count, model, provider,
  tasks[{index, goal, log, status}]}`. **`tasks[].status` TIDAK dipakai untuk status** (basi: tetap
  `"running"` walau tugas sudah selesai; lihat §2). `goal` sudah dipotong 500 char; `log` = path absolut.
- `task-<index>.log`: transkrip append-only Hermes.

Format baris log (`agent/subagents/live_log.py` Hermes, `LiveTranscriptWriter.event`):

```
HH:MM:SS <jenis><padding>| <teks>
```

`jenis` ∈ `user`, `start`, `tool`, `result`, `assistant`, `think`, `final` (mulai kolom 10; pemisah `|` di
sekitar kolom 19, ada spasi padding). Kepala (sebelum baris berjenis): `=== Hermes subagent live transcript ===`,
`delegation: ...   task: ...`, `goal: ...`, `started: YYYY-MM-DD HH:MM:SS`, `(append-only; ...)`, `====...`.

Baris `final` = penanda siklus hidup. Bentuk nyata yang ada di mesin ini:

- `HH:MM:SS final    | status=completed duration=5401.85s summary: <ringkasan>` (saat subagent selesai; ada summary)
- `HH:MM:SS final    | end status=completed exit_reason=completed` (penutup; bisa juga
  `end status=failed exit_reason=... error: <pesan>` atau `end status=interrupted ...`)
- status teramati: `completed`, `interrupted`; Hermes juga bisa menghasilkan `failed`/error.

## 2. Kartu: nilai field (sumber `hermes-delegation`)

Satu kartu per (profil, deleg_id, index task) yang berkas log-nya ada. Urutan: satu kartu tiap task.

| field | nilai |
|---|---|
| `id` | `hermes-delegation:<profile>:<deleg_id>/<index>` (mis. `hermes-delegation:leo:deleg_b09f3389/1`) |
| `source` | `hermes-delegation` |
| `harness` | `Hermes subagent` |
| `agent` | `<profile>` (mis. `leo`; `default` untuk profil default) — sama seperti sumber `hermes-chat` |
| `machine` | `host` |
| `title` | `goal` tugas (manifest `tasks[].goal`; kalau kosong ambil baris kepala `goal:`), spasi/baris baru dirapikan, potong 120 char (aturan `clean_field` yang sudah ada) |
| `open` | `["open", "-t", "<path absolut task-<index>.log>"]` |
| `lastAt` | ISO waktu aktivitas terakhir = **mtime berkas log** (detik bulat), selalu ada |
| `tool` | nama alat/aktivitas baris terakhir log (§3); hilangkan kuncinya kalau tak terbaca |
| `summary` | ringkasan final (§2a) untuk kartu selesai/gagal; hilangkan kuncinya kalau tak ada |

`since`, `state`, `reason`, `exit` menurut aturan di bawah.

### 2a. Status (dari ekor log, BUKAN dari manifest)

Baca ekor log (≥ 64 KiB terakhir cukup; ambil baris-baris lengkap yang cocok pola §1). Cari baris berjenis
`final`.

**Ada baris `final`** → tugas sudah berakhir:

- `status` = kata sesudah `status=` pada baris `final` **terakhir** yang memuat `status=` (bentuk `status=` dan
  `end status=` dua-duanya sah; ambil yang paling akhir).
- `status == completed` → `state: "done"`, `since` = mtime berkas (waktu selesai), tanpa `reason`.
- status lain (`failed`, `interrupted`, `error`, `cancelled`, …) → `state: "stuck"`, `reason: "failed"`,
  `since` = mtime berkas, `exit` tidak diisi (null).
- `summary` = teks sesudah `summary: ` dari baris `final` terakhir yang memuatnya; kalau tak ada → teks sesudah
  `error: ` dari baris `final` terakhir yang memuatnya; kalau tak ada → tanpa `summary`. Potong 400 char.
- Kartu `done` disertakan **hanya bila** waktu selesai (mtime) `>=` awal hari lokal (`day0()`). Kartu `stuck`
  selalu disertakan.

**Tidak ada baris `final`** → tugas masih berjalan:

- `since` = waktu mulai: baris kepala `started: YYYY-MM-DD HH:MM:SS` (waktu lokal; sama dengan
  `manifest.started`); kalau tak terbaca pakai `manifest.started`.
- Kalau `now - lastAt > 600` detik (tanpa aktivitas 10 menit) → `state: "stuck"`, `reason: "silent"`,
  `since` = `lastAt` (mtime) → UI menampilkan "Tanpa kabar sejak <jam aktivitas terakhir>".
- Selain itu → `state: "working"`, `since` = waktu mulai, `reason` kosong.

Ambang 600 s = ambang yang sudah dipakai sumber `hermes-kanban` (`board.rs` `src_hermes_kanban`).

### 2b. `tool` — nama alat/aktivitas baris terakhir

Ambil baris **terakhir** log yang cocok pola `HH:MM:SS <jenis> | <teks>`:

- `jenis == tool`: teks berbentuk `-> nama(args)` → `tool` = teks sesudah `-> ` sampai `(` pertama (kalau tak
  ada `(`, sampai spasi pertama). Contoh: `-> terminal(n=$(grep ...` → `terminal`; `-> skill_view(antislop)` →
  `skill_view`; `-> process_manage(wait ...` → `process_manage`.
- `jenis == result`: teks `nama ok 0.1s: {...}` / `nama ERROR 1.2s: ...` → `tool` = token pertama (`terminal`).
- jenis lain: apa adanya (`assistant`, `think`, `user`, `start`, `final`).
- Rapikan karakter kontrol, potong ≤ 40 char. Tak cocok pola → tanpa kunci `tool` (kartu tetap sah).

### 2c. Yang TIDAK boleh dilakukan

- **Baca-saja**: jangan menulis/menghapus/mengubah apa pun di `~/.hermes/**` (folder delegation, cache,
  state.db). Jangan menjalankan `hermes`, `sidekick watch`, atau apa pun yang menulis state Budi.
- Jangan menyalin isi log mentah ke board.json; hanya field di §2.
- Salinan papan untuk worker (`BOARD_ALLOW_JQ` di `rust/src/watch.rs`) ikut memuat `lastAt`, `tool`, `summary`
  supaya durasi/catatan tampil di papan worker; `open` tetap tersaring seperti sekarang. Salinan web
  (`WEB_BOARD_JQ`) tidak berubah aturannya.
- Jangan mengubah keluaran sumber lain (`hermes-chat`, `hermes-kanban`, dst. termasuk `subs`), `sessions[]`,
  `workers[]`, `machines[]`, urutan `sources[]` selain menambah `hermes-delegation` sesudah `hermes-chat`.
- Jangan mengubah fixture demo (`rust/app/src/demo.rs` BOARD_JSON) atau `rust/tests/compat/**`.
- Jangan menambal Hermes; usulan perbaikan Hermes ditulis terpisah (lane Max).

### 2d. Gabung & dedup

- Satu kartu per (profil, deleg_id, index). Id unik; tak ada kartu kembar dari sumber ini.
- Kartu `hermes-chat`/`hermes-kanban` induk tidak diubah (badge `subs` U141 tetap). Kartu ini menambah rincian
  per task, bukan menggantikan kartu induk.
- Bila tidak ada satu pun akar delegation yang ada (mesin tanpa Hermes) → sumber mengembalikan exit 3 (sumber
  ditiadakan), seperti `hermes-chat` tanpa `state.db`. Ada akar tapi kosong → array kosong sah.

Contoh kartu (data nyata 2026-12-22 17:33 WITA):

```json
{"id":"hermes-delegation:leo:deleg_b09f3389/1","source":"hermes-delegation","harness":"Hermes subagent","agent":"leo","machine":"host","title":"Sambungkan Pusat Aturan ke CENTER, MyPerum, Loket, Cek keaslian ...","state":"working","since":"2026-12-22T15:17:35+08:00","reason":null,"exit":null,"open":["open","-t","/Users/air_buddy/.hermes/profiles/leo/cache/delegation/live/deleg_b09f3389/task-1.log"],"lastAt":"2026-12-22T17:33:18+08:00","tool":"process_manage"}
```

Kartu selesai (task 0 delegasi yang sama) punya `"state":"done"`, `"since":"2026-12-22T16:47:38+08:00"`, dan
`"summary":"KEU-1 selesai dan sudah lolos uji. Tidak ada yang diterbitkan, ..."`.

## 3. Tampilan (app Rust + web) — field kartu baru

Tak ada field yang diganti nama/dihapus; tiga field opsional baru: `lastAt` (ISO), `tool` (string),
`summary` (string). Kartu tanpa field baru tampil **persis seperti sekarang** (tanpa baris kosong).
Kartu sumber lain tidak berubah.

### 3a. Baris waktu (`card_when` / `when` di web)

- `state == working` **dan** `lastAt` ada: sesudah teks `since %@` tambahkan durasi berjalan:
  `<since HH:MM> · <fmt_wait(ts - since)>` → EN `since 15:17 · 1 h 45 min`, ID `sejak 15.17 · 1 j 45 mnt`
  (pakai `fmt_wait` yang ada). `ts` = waktu papan (`b.ts` / `board.ts`). Kartu working tanpa `lastAt`: tetap
  `since HH:MM`.
- `state == stuck`, `reason == "failed"`, `exit` null: tulis `Failed` (kunci `Failed`, ID `Gagal`; sudah ada di
  xcstrings). Dengan `exit` angka: tetap `Failed · exit N` seperti sekarang. Web sama.

### 3b. Baris catatan (`card_note` di app; elemen di web)

`card_note(card, ts) -> Option<String>`:

- `state == working` atau (`state == stuck` dan `reason == "silent"`): kalau `lastAt` ada →
  `<ago> · <tool>` (atau `<ago>` saja kalau `tool` kosong).
  `<ago>`: selisih `ts - lastAt` < 60 detik → `t("just now")`; selain itu `tf("%@ ago", &[&fmt_wait(selisih)])`
  → EN `3 min ago` / ID `3 mnt lalu`.
- `state == done` atau (`state == stuck` dan `reason == "failed"`): `summary` (apa adanya) kalau ada.
- selain itu → `None`.

Kunci xcstrings baru (EN = kunci, ID = terjemahan, bentuk entri sama dengan tetangganya):

- `%@ ago` → `%@ lalu`
- `just now` → `baru saja`

`fmt_wait` sudah ada (`%lld min` → `%lld mnt`, `%lld h %lld min` → `%lld j %lld mnt`).

Letak di kartu Papan: **satu baris kecil (12 pt, warna text2) di bawah baris waktu**, lebar penuh kartu,
`wrap_lines` maksimal 2 baris (seperti judul). Tinggi kartu (`total`) ikut bertambah. Teks catatan masuk daftar
teks aksibilitas kartu (di app: daftar `ax` pada hit kartu; di web: atribut/teks yang dibaca pembaca layar).
Judul kartu tetap `title` 2 baris seperti sekarang.

Web (`rust/web/index.html`): perubahan sama di `card()`/`when()` + kamus `T.en`/`T.id` (pola `S.subs` /
`S.failed` yang sudah ada). Kartu `ro`/worker copy: field `open` tetap disaring seperti sekarang.

### 3c. Yang sengaja TIDAK dikerjakan

- Format log Hermes tidak diubah (usulan ke lane Max/hermes-agent terpisah).
- Fixture demo tidak diubah (tes hitungan kartu demo harus tetap sama).
- Tidak ada kartu/kolom baru di luar Papan; tidak ada tombol aksi baru; `hermes-delegation` bukan sumber yang
  bisa dijawab (tanpa actions).
