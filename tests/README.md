# NES test ROMs

The ROM binaries are kept locally in `test-roms/`, which is intentionally ignored by Git. They come from the community collection at <https://github.com/christopherpow/nes-test-roms> and are not copied into this project’s history.

To get the collection:

```sh
git clone --depth 1 https://github.com/christopherpow/nes-test-roms.git test-roms
```

Run the automated subset with:

```sh
./scripts/run_rom_tests.sh
```

Pass an optional substring to select test names, such as `./scripts/run_rom_tests.sh ppu_` or `./scripts/run_rom_tests.sh instr_`. The list and frame limits are in `tests/rom-tests.tsv`. The automated subset currently uses ROMs that report completion through the common `$6000` status signature. CPU instruction suites that need trace comparison, branch timing ROMs that report results by screen/beeps, and ROMs needing interactive menu selection require other harness modes and are not in this list yet.

These are third-party homebrew test ROMs. Their source, authorship, and any individual distribution terms remain with their respective authors; consult each ROM’s included documentation before redistributing the binaries.

## MMC3 revision ROMs

`mmc3_test/6-MMC6.nes` and `mmc3_test_2/rom_singles/6-MMC3_alt.nes` test the *alternate* MMC3 IRQ and are not in the manifest, because their iNES 1.0 header means the normal chip. To run them, copy the ROM and make it a NES 2.0 image with submapper 4 and 8 KiB of PRG RAM (the harness reads results at `$6000`):

```python
d = bytearray(open("6-MMC3_alt.nes", "rb").read())
d[7] = (d[7] & 0xF0) | 0x08   # NES 2.0
d[8] = 4 << 4                 # submapper 4
d[10] = 0x07                  # 8 KiB PRG RAM
open("/tmp/alt.nes", "wb").write(d)
```

then `ROM=/tmp/alt.nes FRAMES=2500 cargo test rom_harness -- --ignored --nocapture`.

## Holy Mapperel (board tests)

[Holy Mapperel](https://github.com/pinobatch/holy-mapperel) checks bank switching, CHR/PRG RAM and mirroring for
many boards. It needs `cc65`, Python 3 and Pillow. In a clone of it:

```sh
mkdir -p obj/nes testroms
make testroms/M1_P128K_C128K.nes   # this generates every board image
```

It reports on screen, so dump a frame. The harness then fails for lack of a `$6000` status, which is expected:

```sh
ROM=path/to/M2_P128K_CR8K_V.nes FRAMES=900 DUMP_PPM=/tmp/m2.ppm cargo test rom_harness -- --ignored
```

A detailed test result of `0000` means the board passed. For AxROM use `M7_P128K_CR8K.nes`; set header byte 8 to
`0x20` to run it as submapper 2 (with bus conflicts).
For GxROM use `M66_P64K_C16K_V.nes` (MHROM); the board line should read "MHROM" and "PRG RAM missing", with detailed result
`0000`. Header byte 8 `0x20` runs it as submapper 2.
For Color Dreams use `M11_P64K_C64K_V.nes` (CHR ROM) and `M11_P64K_CR32K_V.nes` (32 KiB CHR RAM); the board line should read
"PRG RAM missing" and the detailed result `0000` for both. Header byte 8 `0x20` runs them as submapper 2 (with bus conflicts); they
pass that way too.
