// Copyright 2026 amrxsv and Rufur contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Insert an original, fixed-advance DefineFont2 test font into the ASC output.
import { readFileSync, writeFileSync } from "node:fs";
import { inflateSync } from "node:zlib";
const swf = new URL("./Hidden.swf", import.meta.url);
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
const name = Buffer.from("ControlTest\0");
// Give the controls a visible bar and nonzero advance so a glyph lookup is observable.
const codes = [0x627, 0x628, 0x62a, 0x200b, 0x200c, 0x200d, 0x200e, 0x200f, 0x202e, 0x2066, 0xfeff];
for (const _ of codes.slice(3)) glyphs.push(shape([[320,-768,128,960]]));
let offset = 2 * (codes.length + 1);
const offsets = glyphs.flatMap(g => {const here=offset; offset+=g.length; return u16(here)});
const bounds = bytes(bits(12,5)+[0,768,-768,192].map(n=>bits(n,12)).join(""));
// Pair beh with teh and each control. 256 units at 40 px adds 10 px.
const pairs = codes.slice(2);
const font = [...u16(1),0x84,0,name.length,...name,...u16(codes.length),...offsets,...u16(offset),
    ...glyphs.flat(),...codes.flatMap(u16),...u16(800),...u16(200),...u16(0),
    ...codes.flatMap(() => u16(768)),...codes.flatMap(() => bounds),...u16(pairs.length),
    ...pairs.flatMap(right => [0x628, right, 256].flatMap(u16))];
const tag = Buffer.from([...u16((48<<6)|63),...u32(font.length),...font]);
// ASC stops after ShowFrame. Count the SWF End tag in FileLength too.
const end = Buffer.from(u16(0));
const header = Buffer.from([70,87,83,raw[3],...u32(8+body.length+tag.length+end.length)]);
const out = Buffer.concat([header,body.subarray(0,pos),tag,body.subarray(pos),end]);
writeFileSync(new URL("./EmbeddedHidden.swf",import.meta.url), out);
