package {
import flash.display.Sprite;
import flash.geom.Rectangle;
import flash.text.TextField;
import flash.text.TextFormat;

// Two device-font fields: a right-to-left word, and a Latin run followed by the
// same word. TestArabic.ttf gives every glyph an advance of half the font size,
// so at size 10 a glyph is 5 pixels wide and the expected widths are arithmetic:
//   "سلام"      shapes to 3 glyphs (seen-initial, lam-alef, meem-isolated) -> 15
//   "ab سلام"   shapes to 3 Latin glyphs + the same 3           -> 30
// The characters are drawn from right to left, so a character's bounds are
// where it is drawn, not where its logical position would be: in the word the
// meem is at 2, the lam-alef at 7 and the seen at 12. The alef is merged into
// the ligature, so it has no width and no bounds, and every cell stays inside
// the 15 pixels the text draws at. getCharIndexAtPoint reads the same cells, so
// a click and the caret it produces cannot disagree.
[SWF(width="200", height="120")]
public class Test extends Sprite {
    public function Test() {
        stage.scaleMode = "noScale";
        addField(0, "\u0633\u0644\u0627\u0645");
        addField(40, "ab \u0633\u0644\u0627\u0645");
        addField(80, "A");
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

        trace("text " + field.length + ": " + field.textWidth + "x" + field.textHeight);
        for (var i:int = 0; i < field.length; i++) {
            var b:Rectangle = field.getCharBoundaries(i);
            trace("  bounds " + i + ": " + (b == null ? "null" : b.x + "+" + b.width));
        }
        for (var x:Number = 2; x < 34; x += 5) {
            trace("  at " + x + ": " + field.getCharIndexAtPoint(x, 5));
        }
    }
}
}
