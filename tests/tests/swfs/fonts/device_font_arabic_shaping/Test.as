package {
import flash.display.Sprite;
import flash.events.Event;
import flash.geom.Rectangle;
import flash.text.TextField;
import flash.text.TextFormat;

// Four device-font fields: a right-to-left word, a Latin run followed by the
// same word, that word between two Latin runs, and a Latin control.
// TestArabic.ttf gives every glyph an advance of half the font size, so at size
// 10 a glyph is 5 pixels wide and the expected widths are arithmetic:
//   "سلام"        shapes to 3 glyphs (seen-initial, lam-alef, meem-isolated) -> 15
//   "ab سلام"     shapes to 3 Latin glyphs + the same 3                      -> 30
//   "ab سلام cd"  the same, with the run drawn from 17 to 32                -> 45
// The characters are drawn from right to left, so a character's bounds are
// where it is drawn, not where its logical position would be: in the word the
// meem is at 2, the lam-alef at 7 and the seen at 12. The alef is merged into
// the ligature, so it has no width and no bounds, and every cell stays inside
// the 15 pixels the text draws at.
//
// Two different paths read that table. `getCharIndexAtPoint` reads each
// character's bounds. The caret does not: a click asks the layout's character
// table which boundary it is nearest, and a wrong answer there is invisible to
// a bounds check. input.json clicks the fields one frame at a time, and the
// selection is reported on every frame after the first.
[SWF(width="200", height="160")]
public class Test extends Sprite {
    private var fields:Array = [];
    private var frame:int = 0;

    public function Test() {
        stage.scaleMode = "noScale";
        addField(0, "\u0633\u0644\u0627\u0645");
        addField(40, "ab \u0633\u0644\u0627\u0645");
        addField(80, "A");
        addField(120, "ab \u0633\u0644\u0627\u0645 cd");
        addEventListener(Event.ENTER_FRAME, onFrame);
    }

    private function addField(y:Number, text:String):void {
        var field:TextField = new TextField();
        field.type = "input";
        field.x = 0;
        field.y = y;
        field.width = 200;
        field.height = 30;
        field.border = true;
        var format:TextFormat = new TextFormat("TestArabic", 10);
        field.defaultTextFormat = format;
        field.text = text;
        addChild(field);
        fields.push(field);

        trace("text " + field.length + ": " + field.textWidth + "x" + field.textHeight);
        for (var i:int = 0; i < field.length; i++) {
            var b:Rectangle = field.getCharBoundaries(i);
            trace("  bounds " + i + ": " + (b == null ? "null" : b.x + "+" + b.width));
        }
        for (var x:Number = 2; x < 34; x += 5) {
            trace("  at " + x + ": " + field.getCharIndexAtPoint(x, 5));
        }
    }

    private function onFrame(event:Event):void {
        frame++;
        if (frame < 2) {
            return;
        }
        for (var i:int = 0; i < fields.length; i++) {
            var field:TextField = fields[i];
            trace("caret " + frame + " " + i + ": " + field.selectionBeginIndex);
        }
    }
}
}
