// Copyright 2026 Rufur contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Insert an original, fixed-advance DefineFont2 test font into the ASC output.
import { readFileSync, writeFileSync } from "node:fs";
import { inflateSync } from "node:zlib";
const swf = new URL("./Caret.swf", import.meta.url);
const raw = readFileSync(swf);
const body = raw[0] === 67 ? inflateSync(raw.subarray(8)) : raw.subarray(8);
const first = Math.ceil((5 + 4 * (body[0] >> 3)) / 8) + 4;
if (body.readUInt16LE(first) >>> 6 !== 69) throw Error("Expected FileAttributes");
const pos = first + 6;
const u16 = n => [n & 255, (n >>> 8) & 255];
const u32 = n => [...u16(n), ...u16(n >>> 16)];
const bits = (v,n) => (v & ((1<<n)-1)).toString(2).padStart(n,"0");
const bytes = s => (s + "0000000").match(/.{8}/g).map(b=>parseInt(b,2));
function shape(rectangles) {
    let s = "00010000";
    for (const [x,y,w,h] of rectangles) {
        s += "000101" + bits(12,5) + bits(x,12) + bits(y,12) + "1";
        for (const [dx,dy] of [[w,0],[0,h],[-w,0],[0,-h]]) {
            s += "11" + bits(10,4) + "1" + bits(dx,12) + bits(dy,12);
        }
    }
    return bytes(s+"000000");
}
const bowl = [[84,-342,70,219],[614,-342,70,219],[84,-123,600,73]];
const glyphs = [
    shape([[340,-695,83,645]]),
    shape([...bowl,[332,40,104,100]]),
    shape([...bowl,[244,-552,100,100],[420,-552,100,100]])
];
const name = Buffer.from("CaretArabic\0");
let offset = 8;
const offsets = glyphs.flatMap(g => {const here=offset; offset+=g.length; return u16(here)});
const bounds = bytes(bits(12,5)+[0,768,-768,192].map(n=>bits(n,12)).join(""));
const font = [...u16(1),0x84,0,name.length,...name,...u16(3),...offsets,...u16(offset),
    ...glyphs.flat(),...u16(0x627),...u16(0x628),...u16(0x62a),...u16(800),...u16(200),...u16(0),
    ...[768,768,768].flatMap(u16),...bounds,...bounds,...bounds,...u16(0)];
const tag = Buffer.from([...u16((48<<6)|63),...u32(font.length),...font]);
const out = Buffer.concat([Buffer.from([70,87,83,raw[3],...u32(8+body.length+tag.length)]),body.subarray(0,pos),tag,body.subarray(pos)]);
writeFileSync(new URL("./EmbeddedCaret.swf",import.meta.url), out);
