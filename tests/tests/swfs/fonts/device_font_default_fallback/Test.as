// Copyright 2026 amrxsv. Licensed under MIT OR Apache-2.0.
package {
    import flash.display.Sprite;
    import flash.text.TextField;
    import flash.text.TextFormat;

    public class Test extends Sprite {
        public function Test() {
            var field:TextField = new TextField();
            addChild(field);
            for each (var face:String in ["_sans", "TestFontA", "_sans"]) {
                field.defaultTextFormat = new TextFormat(face, 10);
                field.text = "a";
                var primary:Number = field.textWidth;
                field.text = "\u0628";
                trace(face, primary, field.textWidth > 0, field.text.length);
            }
        }
    }
}
