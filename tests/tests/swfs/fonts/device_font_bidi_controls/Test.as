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
            // LRI isolates the pair and preserves its internal order.
            t.text = "\u0628 \u2066AB\u2069 \u062a";
            trace(t.getCharBoundaries(3).x < t.getCharBoundaries(4).x);
            trace(t.getCharBoundaries(2) == null, t.getCharBoundaries(5) == null);
        }
    }
}
