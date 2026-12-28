package {
import flash.display.Sprite;
import flash.text.TextField;
import flash.text.TextFormat;

public class Test extends Sprite {
    public function Test() {
        check("مكتبة", 1);
        check("سفينة", 3);
        check("سلام", 1);
        check("abc", 1);
    }

    private function check(word:String, index:int):void {
        var field:TextField = new TextField();
        field.defaultTextFormat = new TextFormat("TestArabic", 20, 0);
        field.text = word;
        addChild(field);
        var cells:Array = [];
        for (var i:int = 0; i < word.length; i++) {
            cells.push(String(field.getCharBoundaries(i)));
        }
        var width:Number = field.textWidth;
        var color:TextFormat = new TextFormat();
        color.color = 0xCC4400;
        field.setTextFormat(color, index, index + 1);
        var same:Boolean = field.textWidth == width;
        for (i = 0; i < word.length; i++) {
            if (String(field.getCharBoundaries(i)) != cells[i]) same = false;
        }
        trace(word, width, same, field.getTextFormat(index, index + 1).color == color.color,
              field.getTextFormat(0, 1).color == 0);
    }
}
}
