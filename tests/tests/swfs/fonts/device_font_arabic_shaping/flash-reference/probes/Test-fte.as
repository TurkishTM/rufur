package {
import flash.display.Sprite;
import flash.system.fscommand;
import flash.text.AntiAliasType;
import flash.text.TextField;
import flash.text.TextFormat;
import flash.text.engine.ElementFormat;
import flash.text.engine.FontDescription;
import flash.text.engine.FontLookup;
import flash.text.engine.TextBlock;
import flash.text.engine.TextElement;
import flash.text.engine.TextLine;

public class Test extends Sprite {
    public function Test() {
        super();
        // scale calibration: same string, same font, same size, both paths
        trace("cal_classic_latin = " + classicWidth("Hello", "Noto Naskh Arabic").toFixed(4));
        trace("cal_fte_latin = " + fteWidth("Hello", "Noto Naskh Arabic").toFixed(4));

        var samples:Array = [
            ["beh_single", "\u0628"],
            ["beh3", "\u0628\u0628\u0628"],
            ["beh3_zwnj", "\u0628\u200C\u0628\u200C\u0628"],
            ["salam", "\u0627\u0644\u0633\u0644\u0627\u0645"],
            ["salam_zwnj", "\u0627\u200C\u0644\u200C\u0633\u200C\u0644\u200C\u0627\u200C\u0645"]
        ];
        for (var i:int = 0; i < samples.length; i++) {
            var n:String = samples[i][0];
            var s:String = samples[i][1];
            trace("both_" + n + "_classic = " + classicWidth(s, "Noto Naskh Arabic").toFixed(4));
            trace("both_" + n + "_fte = " + fteWidth(s, "Noto Naskh Arabic").toFixed(4));
        }
        trace("done");
        fscommand("quit");
    }

    private function classicWidth(s:String, fontName:String):Number {
        var f:TextFormat = new TextFormat();
        f.font = fontName;
        f.size = 20;
        f.color = 0x000000;
        var t:TextField = new TextField();
        t.width = 600;
        t.height = 60;
        t.wordWrap = false;
        t.multiline = false;
        t.autoSize = "none";
        t.embedFonts = false;
        t.selectable = false;
        t.antiAliasType = AntiAliasType.NORMAL;
        t.defaultTextFormat = f;
        t.text = s;
        return t.textWidth;
    }

    private function fteWidth(s:String, fontName:String):Number {
        var fd:FontDescription = new FontDescription();
        fd.fontLookup = FontLookup.DEVICE;
        fd.fontName = fontName;
        var ef:ElementFormat = new ElementFormat(fd, 20, 0x000000);
        var tb:TextBlock = new TextBlock();
        tb.content = new TextElement(s, ef);
        var tl:TextLine = tb.createTextLine(null, 600);
        return tl.textWidth;
    }
}
}
