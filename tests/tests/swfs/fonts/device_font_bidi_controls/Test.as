// Copyright 2026 amrxsv. Licensed under MIT OR Apache-2.0.
package {
    import flash.display.Sprite;
    import flash.text.TextField;
    import flash.text.TextFormat;

    public class Test extends Sprite {
        public function Test() {
            var t:TextField = new TextField();
            t.defaultTextFormat = new TextFormat("TestArabic", 20);
            addChild(t);
            // RLO reverses the Latin pair even inside an Arabic paragraph.
            var source:String = "\u0628 \u202eAB\u202c \u062a";
            t.text = source;
            trace(t.text == source, t.length, t.textWidth);
            trace(t.getCharBoundaries(3).x > t.getCharBoundaries(4).x);
            trace(t.getCharBoundaries(2) == null, t.getCharBoundaries(5) == null);
            // No RTL character. The player setting alone places AB before 09 visually.
            t.text = "09 AB";
            trace("forced", t.getCharBoundaries(0).x > t.getCharBoundaries(3).x);
            // Isolating the Arabic run keeps the surrounding A and B in LTR order.
            t.text = "A \u2067\u0628 09\u2069 B";
            trace("RLI", t.getCharBoundaries(0).x < t.getCharBoundaries(9).x);
            // Without LRI, A and BC form a single Latin run.
            t.text = "A \u2066BC\u2069 \u0628";
            trace("LRI", t.getCharBoundaries(0).x > t.getCharBoundaries(3).x);
        }
    }
}
