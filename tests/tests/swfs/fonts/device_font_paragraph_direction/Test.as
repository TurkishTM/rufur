// Copyright 2026 amrxsv. Licensed under MIT OR Apache-2.0.
package {
    import flash.display.Sprite;
    import flash.text.engine.*;

    public class Test extends Sprite {
        public function Test() {
            var s:String = "A \u0628 B A \u0628 B";
            var format:ElementFormat = new ElementFormat(new FontDescription("TestArabic"), 20);
            var block:TextBlock = new TextBlock(new TextElement(s, format), null, null, "rotate0", "roman", 1);
            var first:TextLine = block.createTextLine(null, 65);
            var last:TextLine = block.createTextLine(first, 65);
            trace(block.bidiLevel, first.width == first.textWidth, first.specifiedWidth);
            trace(last != null && last.textBlockBeginIndex == first.rawTextLength);
            trace(last != null && first.rawTextLength + last.rawTextLength == s.length);
            trace(block.content.rawText == s);
            block.bidiLevel = 0;
            trace(first.validity);

            // Each face must contribute its own advance. TestFontA advances
            // one em per 'a', TestArabic advances half an em per beh.
            var parts:Vector.<ContentElement> = new <ContentElement>[
                new TextElement("a", new ElementFormat(new FontDescription("TestFontA"), 12)),
                new TextElement("\u0628", format),
                new TextElement("a", new ElementFormat(new FontDescription("TestFontA"), 16))
            ];
            var mixed:TextBlock = new TextBlock(new GroupElement(parts), null, null, "rotate0", "roman", 1);
            var line:TextLine = mixed.createTextLine(null, 200);
            trace("mixed", line.rawTextLength, line.width, line.specifiedWidth);

            // A soft break after the only Arabic letter leaves a Latin tail.
            var tail:String = "\u0628 AB AB AB AB AB AB";
            block = new TextBlock(new TextElement(tail, format));
            first = block.createTextLine(null, 65);
            var second:TextLine = block.createTextLine(first, 65);
            var third:TextLine = block.createTextLine(second, 65);
            trace("continued", second.width == second.textWidth, third != null &&
                third.textBlockBeginIndex == first.rawTextLength + second.rawTextLength);

            // CRLF and the Unicode line separator both start a fresh line.
            block = new TextBlock(new TextElement("\u0628\r\nAB\u2028\u0628", format));
            first = block.createTextLine(null, 65);
            second = block.createTextLine(first, 65);
            third = block.createTextLine(second, 65);
            trace("breaks", first.rawTextLength, second.textBlockBeginIndex,
                second.rawTextLength, third.textBlockBeginIndex, third.rawTextLength);
        }
    }
}
