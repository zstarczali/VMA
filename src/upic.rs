//! `.upic_load "f"` / `.upic_palette` / `.upic_init [shift]` / `.upic_show`: a 320×200 picture with any of
//! the 16 colours on every pixel, for a C64 Ultimate / Ultimate 64 Elite-II at 64 MHz.
//!
//! The VIC's display is off and the CPU writes $D020 once a pixel: 63 cycles for 8 pixels. `.upic_init`
//! puts the cycle-exact code at fixed places, so the macros need no alignment: the line routine at
//! $1000-$18FF, a table at $1900, the display routine at $1A00. The picture is at $2000-$BFFF, one page
//! per byte column: rows 0-199, two pixels a byte (low nibble = left), the 16 colours at offset 200 of
//! page 0, "UPIC", version, border and the own-colours flag at offset 200 of page 1.

use crate::files::NoFiles;

pub const PIC: i64 = 0x2000;
pub const SIZE: usize = 40960;
pub const SHOW: i64 = 0x1A00;
/// The border colour the line routine writes after a row (`UPIC_BORDER`).
pub const BORDER: i64 = 0x1AFD;
/// What `.upic_init` writes at run time: the program must not be there.
pub const RUNTIME: (i64, i64) = (0x1000, 0x1AFF);

pub const INIT_SIZE: i64 = 507;
pub const PALETTE_SIZE: i64 = 72;
pub const SHOW_SIZE: i64 = 3;

/// The largest shift that leaves both delays of a line in range.
pub const SHIFT_MAX: f64 = 300.0;

const META: usize = 256 + 200;
// the 320×200 window of a .upic file (384×256)
const FILE_X: usize = 32;
const FILE_Y: usize = 26;

/// A picture file as the 40960 bytes of the display routine: Upic 1.3 (.upic, 49408 bytes; 49152 without
/// header, as the older converter writes it) or the Hi-Res editor's viewer data.
pub fn picture(src: &[u8]) -> Option<Vec<u8>> {
    if src.len() == SIZE {
        return (&src[META..META + 5] == b"UPIC\x01").then(|| src.to_vec());
    }
    let v13 = src.len() == 49408 && src[0] == 0x55 && src[7] == 0xAE;
    if !v13 && src.len() != 49152 {
        return None;
    }
    let pixels = if v13 { &src[256..] } else { src };
    let mut out = vec![0u8; SIZE];
    for c in 0..160 {
        let from = (c + FILE_X / 2) * 256 + FILE_Y;
        out[c * 256..c * 256 + 200].copy_from_slice(&pixels[from..from + 200]);
    }
    if v13 {
        out[200..248].copy_from_slice(&src[0xD0..0x100]);
    }
    out[META..META + 7].copy_from_slice(&[b'U', b'P', b'I', b'C', 1, pixels[0] & 15, v13 as u8]);
    Some(out)
}

const EQUATES: &str = ".const UPIC_PIC = $2000
.const UPIC_CODE = $1000
.const UPIC_HI = $1900
.const UPIC_SHOW = $1A00
.const UPIC_BORDER = $1AFD
.const UPIC_VARS = $1AFE
";

/// The display routine and the delay of a line, at $1A00. `UPIC_SHIFT` comes in front.
const PAGE: &str = ".const UPIC_A = 754 + UPIC_SHIFT
.const UPIC_AR = 2 + ((UPIC_A - 6) % 5)
.const UPIC_AN = (UPIC_A - 4 - UPIC_AR) / 5
.const UPIC_B = 388 - UPIC_SHIFT
.const UPIC_BR = 2 + ((UPIC_B - 6) % 5)
.const UPIC_BN = (UPIC_B - 4 - UPIC_BR) / 5
* = $1A00
upic_show:
    LDA $D011
    BMI upic_show
    LDA $D012
    CMP #46
    BNE upic_show
    LDA #47
upic_edge:
    CMP $D012
    BNE upic_edge
    BIT $02
    LDA #48
    JSR upic_line
    LDX #21
upic_s1:
    DEX
    BNE upic_s1
    NOP
    CMP $D012
    BEQ upic_t1
    NOP
    BIT $02
upic_t1:
    LDA #49
    JSR upic_line
    LDX #21
upic_s2:
    DEX
    BNE upic_s2
    NOP
    NOP
    NOP
    CMP $D012
    BEQ upic_t2
    BIT $02
upic_t2:
    LDA #50
    JSR upic_line
    LDX #22
upic_s3:
    DEX
    BNE upic_s3
    NOP
    CMP $D012
    BEQ upic_t3
    NOP
upic_t3:
    JSR upic_line
    LDY #$00
    LDX #25
upic_s4:
    DEX
    BNE upic_s4
    NOP
upic_row:
    LDX #UPIC_AN
upic_r1:
    DEX
    BNE upic_r1
    JMP upic_slide_a + 7 - UPIC_AR
upic_slide_a:
    .byte $C9, $C9, $C9, $C9, $C5, $EA
    JMP UPIC_CODE
upic_tail:
    LDX $02
    BEQ upic_r2
    LDX #24
upic_rn:
    DEX
    BNE upic_rn
    NOP
    NOP
    NOP
upic_r2:
    LDX #UPIC_BN
upic_r3:
    DEX
    BNE upic_r3
    JMP upic_slide_b + 7 - UPIC_BR
upic_slide_b:
    .byte $C9, $C9, $C9, $C9, $C5, $EA
    INY
    CPY #200
    BNE upic_row
    RTS
upic_line:
    LDX $02
    BEQ upic_l1
    LDX #24
upic_ln:
    DEX
    BNE upic_ln
    NOP
    NOP
    NOP
upic_l1:
    LDX #255
upic_l2:
    DEX
    BNE upic_l2
    LDX #255
upic_l3:
    DEX
    BNE upic_l3
    LDX #255
upic_l4:
    DEX
    BNE upic_l4
    RTS
upic_rti:
    RTI
";

/// `.upic_palette`: the picture's own colours to the Ultimate Command Interface (target 4, command $52).
const PALETTE: &str = "    LDA UPIC_PIC+$1CE
    BEQ pal_done
    LDA $DF1D
    CMP #$C9
    BNE pal_done
pal_idle:
    LDA $DF1C
    AND #$30
    BEQ pal_send
    AND #$20
    BEQ pal_idle
    LDA #$02
    STA $DF1C
    BNE pal_idle
pal_send:
    LDA #$04
    STA $DF1D
    LDA #$52
    STA $DF1D
    LDX #$00
pal_byte:
    LDA UPIC_PIC+200,X
    STA $DF1D
    INX
    CPX #48
    BNE pal_byte
    LDA #$01
    STA $DF1C
pal_busy:
    LDA $DF1C
    AND #$30
    CMP #$10
    BEQ pal_busy
    LDA #$02
    STA $DF1C
pal_done:
";

/// `.upic_init`: interrupts and sprites off, the display routine to $1A00, 64 MHz; without it C = 1 and
/// nothing else is touched. Then display and ROMs off, PAL or NTSC, the table and the line routine, C = 0.
const INIT: &str = "    SEI
    LDA #$00
    STA $D015
    STA $02
    LDX #$00
page_copy:
    LDA done,X
    STA UPIC_SHOW,X
    INX
    CPX #PAGE_LEN
    BNE page_copy
    LDA #$8F
    STA $D031
upic_speed:
    LDA $D031
    CMP #$FF
    BEQ speed_bad
    LDA #$00
    STA UPIC_VARS
    STA UPIC_VARS+1
speed_loop:
    LDA #$FF
    STA $DD04
    STA $DD05
    LDA #$11
    STA $DD0E
    JSR upic_line
    JSR upic_line
    JSR upic_line
    LDA #$00
    STA $DD0E
    LDA $DD05
    CMP #$FF
    BNE speed_slow
    LDA $DD04
    CMP #40
    BCS speed_ok
speed_slow:
    INC UPIC_VARS
    BNE speed_loop
    INC UPIC_VARS+1
    LDA UPIC_VARS+1
    CMP #4
    BNE speed_loop
speed_bad:
    LDA #$00
    STA $D031
    SEC
    JMP done
speed_ok:
    LDA #$0B
    STA $D011
    LDA #$35
    STA $01
    LDA #<upic_rti
    STA $FFFA
    LDA #>upic_rti
    STA $FFFB
    LDA UPIC_PIC+$1CD
    STA UPIC_BORDER
    STA $D020
std_1:
    BIT $D011
    BMI std_1
std_2:
    BIT $D011
    BPL std_2
    LDY #$00
std_3:
    LDA $D012
    CMP #$20
    BEQ std_set
    BIT $D011
    BMI std_3
    INY
std_set:
    STY $02
    LDX #$00
hi_loop:
    TXA
    LSR
    LSR
    LSR
    LSR
    STA UPIC_HI,X
    INX
    BNE hi_loop
    LDA #<UPIC_CODE
    STA $FB
    LDA #>UPIC_CODE
    STA $FC
    LDA #(>UPIC_PIC)+3
    STA $FE
    LDA #$B0
    STA $FD
gen_copy:
    LDA #$B9
    JSR gen_abs
    LDA #$85
    JSR gen_put
    LDA $FD
    JSR gen_put
    CLC
    LDA $FE
    ADC #4
    STA $FE
    INC $FD
    LDA $FD
    CMP #$D8
    BNE gen_copy
    LDA #>UPIC_PIC
    STA $FE
    LDA #$B0
    STA $FD
gen_char:
    LDX #3
gen_abs3:
    LDA #$BE
    JSR gen_abs
    JSR gen_pair
    INC $FE
    DEX
    BNE gen_abs3
    LDA #$A6
    JSR gen_put
    LDA $FD
    JSR gen_put
    JSR gen_pair
    INC $FE
    INC $FD
    LDA $FD
    CMP #$D8
    BNE gen_char
    LDY #8
gen_tail:
    LDA tail_code,Y
    STA ($FB),Y
    DEY
    BPL gen_tail
    CLC
    JMP done
gen_abs:
    JSR gen_put
    LDA #$00
    JSR gen_put
    LDA $FE
gen_put:
    LDY #$00
    STA ($FB),Y
    INC $FB
    BNE gen_ret
    INC $FC
gen_ret:
    RTS
gen_pair:
    LDY #8
gen_pair1:
    LDA pair_code,Y
    STA ($FB),Y
    DEY
    BPL gen_pair1
    CLC
    LDA $FB
    ADC #9
    STA $FB
    BCC gen_ret
    INC $FC
    RTS
pair_code:
    .byte $8E, $20, $D0, $BD, $00, >UPIC_HI, $8D, $20, $D0
tail_code:
    .byte $AD, <UPIC_BORDER, >UPIC_BORDER, $8D, $20, $D0, $4C, <upic_tail, >upic_tail
done:
";

fn assemble(source: &str) -> Vec<u8> {
    crate::build_raw(source, &NoFiles).map(|b| b.segments.into_iter().flat_map(|s| s.1).collect()).unwrap_or_default()
}

/// The display page and the address of its RTI.
fn page(shift: i64) -> (Vec<u8>, i64) {
    let bytes = assemble(&format!("{EQUATES}.const UPIC_SHIFT = {shift}\n{PAGE}"));
    let rti = SHOW + bytes.len() as i64 - 1;
    (bytes, rti)
}

/// The code jumps over the page it carries: `done` is its first byte, the end comes after it.
pub fn init_bytes(addr: i64, shift: i64) -> Vec<u8> {
    let (page, rti) = page(shift);
    let code = INIT.replace("JMP done", "JMP done+PAGE_LEN");
    let mut out = assemble(&format!(
        "{EQUATES}.const PAGE_LEN = {}\n.const upic_rti = {rti}\n.const upic_tail = {}\n.const upic_line = {}\n* = ${addr:04X}\n{code}",
        page.len(),
        SHOW + TAIL,
        SHOW + LINE,
    ));
    out.extend(page);
    out
}

/// `upic_tail` / `upic_line` in the page.
const TAIL: i64 = 0x69;
const LINE: i64 = 0x89;

pub fn palette_bytes(addr: i64) -> Vec<u8> {
    assemble(&format!("{EQUATES}* = ${addr:04X}\n{PALETTE}"))
}

pub fn show_bytes() -> Vec<u8> {
    vec![0x20, SHOW as u8, (SHOW >> 8) as u8]
}

/// The operand of `.upic_init`: empty = 0.
pub fn shift_expr(raw: &str) -> &str {
    match raw.trim() {
        "" => "0",
        s => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_offsets() {
        for addr in [0x0801, 0x0C37, 0xC0F3] {
            for shift in [-300, -8, 0, 3, 300] {
                assert_eq!(init_bytes(addr, shift).len() as i64, INIT_SIZE, "{addr:04X} {shift}");
            }
            assert_eq!(palette_bytes(addr).len() as i64, PALETTE_SIZE);
        }
        let (page, rti) = page(0);
        assert!(SHOW + page.len() as i64 <= BORDER);
        assert_eq!(page[(rti - SHOW) as usize], 0x40);
        // both start with LDX $02
        assert_eq!(page[TAIL as usize..TAIL as usize + 2], [0xA6, 0x02]);
        assert_eq!(page[LINE as usize..LINE as usize + 2], [0xA6, 0x02]);
        assert!(TAIL < LINE);
    }

    #[test]
    fn pictures() {
        let mut f = vec![0x61u8; 49408];
        f[0] = 0x55;
        f[7] = 0xAE;
        f[0xD0] = 0x12;
        f[256 + 16 * 256 + 26] = 0x3C;
        let p = picture(&f).unwrap();
        assert_eq!((p.len(), p[0], p[1], p[200], p[461], p[462]), (SIZE, 0x3C, 0x61, 0x12, 1, 1));
        assert_eq!(picture(&p).unwrap(), p);
        assert_eq!(picture(&f[256..]).unwrap()[462], 0);
        assert!(picture(&f[1..]).is_none());
        assert!(picture(&vec![0; SIZE]).is_none());
    }
}
