package {
import flash.display.Sprite;
import flash.events.Event;
import flash.text.TextField;
import flash.text.TextFormat;

// One device-font field holding an emoji and four Arabic letters, and two clicks: one at x=15,
// which is left of the text, and one at x=42, on the edge between the emoji and the first
// letter. The paragraph runs right to left, so the text begins at the right of the field and
// ends at the left: the first click is past the end of the text. The caret index is counted in
// UTF-16 code units, so the emoji takes two of them, the edge after it is 2 rather than 1, and
// the end of the text is 6 rather than 5.
[SWF(width="300", height="80")]
public class Test extends Sprite {
    private var field:TextField;
    private var frame:int = 0;

    public function Test() {
        stage.scaleMode = "noScale";
        field = new TextField();
        field.type = "input";
        field.x = 10; field.y = 10; field.width = 280; field.height = 50;
        field.border = true; field.background = true; field.backgroundColor = 0xFFFFFF;
        field.defaultTextFormat = new TextFormat("TestArabic", 24);
        field.text = "\uD83D\uDE00\u0633\u0644\u0627\u0645";
        addChild(field);
        addEventListener(Event.ENTER_FRAME, onFrame);
    }

    private function onFrame(event:Event):void {
        frame++;
        trace("len " + field.length + " caret " + field.selectionBeginIndex);
    }
}
}
