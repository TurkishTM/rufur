// Copyright 2026 Rufur contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.MouseEvent;
    import flash.text.TextField;
    import flash.text.TextFormat;
    public class Caret extends Sprite {
        private var input:TextField;
        private var report:TextField;
        private var clickAt:int = -1;
        private function field(px:int, py:int, w:int, h:int, size:int, font:String, s:String):TextField {
            var t:TextField = new TextField();
            t.x = px;
            t.y = py;
            t.width = w;
            t.height = h;
            t.embedFonts = font == "CaretArabic";
            t.defaultTextFormat = new TextFormat(font, size, 0x162D45);
            t.text = s;
            addChild(t);
            return t;
        }
        public function Caret() {
            field(22, 16, 540, 44, 25, "Arial", "Embedded Arabic  /  Caret boundaries");
            field(22, 62, 510, 32, 17, "Arial", "Click the left half of the third letter (cell 2).");
            input = field(90, 140, 370, 104, 80, "CaretArabic", "\u0628\u0627\u062A\u0628\u0627");
            input.type = "input";
            input.border = true;
            input.borderColor = 0x90ADBF;
            for (var i:int = 0; i < 5; i++) {
                var pos:int = 92 + 60*i;
                field(pos+22, 102, 36, 28, 17, "Arial", String(i));
                graphics.lineStyle(1, 0xB2C7D1);
                graphics.moveTo(pos, 129);
                graphics.lineTo(pos, 247);
            }
            report = field(22, 269, 540, 40, 20, "Arial", "Waiting for click");
            input.addEventListener(MouseEvent.MOUSE_DOWN, clicked);
            addEventListener(Event.ENTER_FRAME, showResult);
        }
        private function clicked(e:MouseEvent):void {
            clickAt = int(e.localX);
        }
        private function showResult(e:Event):void {
            if (clickAt < 0) return;
            var s:String = "Click x = " + clickAt + "     Cell = " + int((clickAt-2)/60) + "     Caret index = " + input.selectionBeginIndex;
            if (report.text != s) {
                report.text = s;
                trace(s);
            }
        }
    }
}
