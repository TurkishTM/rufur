// Copyright 2026 amrxsv and Rufur contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

package {
    import flash.display.Sprite;
    import flash.text.TextField;
    import flash.text.TextFormat;

    public class Hidden extends Sprite {
        private function field(x:int, y:int, width:int, s:String, size:int = 19, embedded:Boolean = false):TextField {
            var t:TextField = new TextField();
            t.x = x;
            t.y = y;
            t.width = width;
            t.height = 52;
            t.embedFonts = embedded;
            var format:TextFormat = new TextFormat(embedded ? "ControlTest" : "Arial", size, 0x183553);
            format.kerning = embedded;
            t.defaultTextFormat = format;
            t.text = s;
            addChild(t);
            return t;
        }

        public function Hidden() {
            field(20, 12, 630, "Embedded Arabic text   /   Control characters", 25);
            field(20, 63, 200, "Inserted character");
            field(245, 63, 190, "Text at 40 px");
            field(455, 63, 90, "Width");
            field(565, 63, 100, "Length");
            var controls:Array = ["", "\u200B", "\u200C", "\u200D", "\u200E", "\u200F", "\uFEFF", "\u202E", "\u2066"];
            var labels:Array = ["None", "U+200B   ZWSP", "U+200C   ZWNJ", "U+200D   ZWJ", "U+200E   LRM", "U+200F   RLM", "U+FEFF   BOM", "U+202E   RLO", "U+2066   LRI"];
            for (var i:int = 0; i < controls.length; i++) {
                var y:int = 96 + 42 * i;
                graphics.lineStyle(1, 0xD0DEE7);
                graphics.moveTo(20, y - 3);
                graphics.lineTo(637, y - 3);
                var s:String = "\u0628" + controls[i] + "\u0627\u062A";
                var t:TextField = field(245, y, 180, s, 40, true);
                var widthText:String = t.textWidth + " px";
                field(20, y + 9, 205, labels[i]);
                field(455, y + 9, 95, widthText);
                field(580, y + 9, 60, String(t.length));
                trace(labels[i], widthText, t.length, t.text == s);
            }
            // Two visible letters still get the font's 10 px pair adjustment.
            trace("Visible pair", field(0, 500, 180, "\u0628\u062A", 40, true).textWidth);
        }
    }
}
