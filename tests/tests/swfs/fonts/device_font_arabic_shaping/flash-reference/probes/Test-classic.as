package {
import flash.display.BitmapData;
import flash.display.Sprite;
import flash.system.fscommand;
import flash.text.AntiAliasType;
import flash.text.TextField;
import flash.text.TextFormat;
import flash.text.TextLineMetrics;

public class Test extends Sprite {
    private var font:String = "Noto Naskh Arabic";

    public function Test() {
        super();
        trace("flash_version = " + flash.system.Capabilities.version);
        trace("swf_version = " + root.loaderInfo.bytes.length);

        // ---------- 1. measurement: NORMAL anti-alias, device text ----------
        var f:TextFormat = new TextFormat();
        f.font = font;
        f.size = 20;
        f.color = 0x000000;

        var tf:TextField = makeField(f, AntiAliasType.NORMAL);
        report(tf, "normal", "latin_hello", "Hello World");
        report(tf, "normal", "arabic_salam", "\u0627\u0644\u0633\u0644\u0627\u0645");
        report(tf, "normal", "arabic_beh3", "\u0628\u0628\u0628");
        report(tf, "normal", "arabic_kaf3", "\u0643\u0643\u0643");
        report(tf, "normal", "arabic_lam_alef", "\u0644\u0627");
        report(tf, "normal", "arabic_basmala", "\u0628\u0633\u0645 \u0627\u0644\u0644\u0647");

        // ---------- 2. same, ADVANCED anti-alias ----------
        var tf2:TextField = makeField(f, AntiAliasType.ADVANCED);
        report(tf2, "advanced", "latin_hello", "Hello World");
        report(tf2, "advanced", "arabic_salam", "\u0627\u0644\u0633\u0644\u0627\u0645");
        report(tf2, "advanced", "arabic_beh3", "\u0628\u0628\u0628");
        report(tf2, "advanced", "arabic_lam_alef", "\u0644\u0627");

        // ---------- 3. second font ----------
        var f3:TextFormat = new TextFormat();
        f3.font = "DejaVu Sans";
        f3.size = 20;
        f3.color = 0x000000;
        var tf3:TextField = makeField(f3, AntiAliasType.NORMAL);
        report(tf3, "dejavu", "arabic_beh3", "\u0628\u0628\u0628");
        report(tf3, "dejavu", "arabic_salam", "\u0627\u0644\u0633\u0644\u0627\u0645");
        report(tf3, "dejavu", "latin_hello", "Hello World");

        // ---------- 4. what the glyphs actually look like ----------
        art(tf, "normal_beh3", "\u0628\u0628\u0628");
        art(tf, "normal_salam", "\u0627\u0644\u0633\u0644\u0627\u0645");
        art(tf, "normal_beh_isolated_plus_beh", "\u0628\u200C\u0628\u200C\u0628");
        art(tf2, "advanced_beh3", "\u0628\u0628\u0628");
        art(tf2, "advanced_salam", "\u0627\u0644\u0633\u0644\u0627\u0645");
        art(tf, "normal_latin", "Hello");

        trace("done");
        fscommand("quit");
    }

    private function makeField(f:TextFormat, aa:String):TextField {
        var t:TextField = new TextField();
        t.width = 400;
        t.height = 60;
        t.wordWrap = false;
        t.multiline = true;
        t.autoSize = "none";
        t.embedFonts = false;
        t.selectable = false;
        t.antiAliasType = aa;
        t.defaultTextFormat = f;
        return t;
    }

    private function widthOf(s:String, aa:String):Number {
        var f:TextFormat = new TextFormat();
        f.font = font;
        f.size = 20;
        f.color = 0x000000;
        var t:TextField = makeField(f, aa);
        t.text = s;
        return t.textWidth;
    }

    private function report(t:TextField, mode:String, name:String, s:String):void {
        t.text = s;
        var lm:TextLineMetrics = t.getLineMetrics(0);
        var sum:Number = 0;
        for (var i:int = 0; i < s.length; i++) {
            sum += widthOf(s.charAt(i), mode == "advanced" ? AntiAliasType.ADVANCED : AntiAliasType.NORMAL);
        }
        var zwnj:String = "";
        for (var k:int = 0; k < s.length; k++) {
            if (k > 0) zwnj += "\u200C";
            zwnj += s.charAt(k);
        }
        var zw:Number = widthOf(zwnj, mode == "advanced" ? AntiAliasType.ADVANCED : AntiAliasType.NORMAL);
        trace("m_" + mode + "_" + name + "_textwidth = " + t.textWidth.toFixed(4));
        trace("m_" + mode + "_" + name + "_linemetrics = " + lm.width.toFixed(4));
        trace("m_" + mode + "_" + name + "_sum_isolated = " + sum.toFixed(4));
        trace("m_" + mode + "_" + name + "_zwnj = " + zw.toFixed(4));
        trace("m_" + mode + "_" + name + "_height = " + t.textHeight.toFixed(4));
    }

    // Coarse ASCII rendering of the actual pixels the player draws.
    private function art(t:TextField, name:String, s:String):void {
        t.text = s;
        var bmd:BitmapData = new BitmapData(180, 34, false, 0xFFFFFF);
        bmd.draw(t);
        var rows:int = 17;
        var cols:int = 60;
        trace("art_" + name + "_begin");
        for (var r:int = 0; r < rows; r++) {
            var line:String = "";
            for (var c:int = 0; c < cols; c++) {
                var px:uint = bmd.getPixel(c * 3, r * 2);
                var rr:int = (px >> 16) & 0xff;
                var gg:int = (px >> 8) & 0xff;
                var bb:int = px & 0xff;
                var dark:int = 255 - Math.min(rr, Math.min(gg, bb));
                line += (dark > 100) ? "#" : (dark > 30 ? "+" : ".");
            }
            trace("art_" + name + "|" + line);
        }
        trace("art_" + name + "_end");
        bmd.dispose();
    }
}
}
