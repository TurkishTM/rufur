import { strict as assert } from "assert";
import { JSDOM } from "jsdom";
import type * as Inner from "../src/internal/player/inner";

let isYoutubeFlashSource: typeof Inner.isYoutubeFlashSource;

interface SavedGlobal {
    name: string;
    descriptor: PropertyDescriptor | undefined;
}

const savedGlobals: SavedGlobal[] = [];

/**
 * Give the module under test the browser globals it expects when it is
 * evaluated, the way it finds them on a real page.
 */
function installDom(): void {
    const dom = new JSDOM("<!doctype html><html><body></body></html>", {
        url: "https://example.com/",
    });
    const win = dom.window as unknown as Record<string, unknown>;
    const globals = globalThis as unknown as Record<string, unknown>;

    for (const name of [
        "window",
        "document",
        "HTMLElement",
        "HTMLScriptElement",
        "HTMLParamElement",
        "HTMLCollection",
        "HTMLTemplateElement",
        "HTMLInputElement",
        "HTMLDivElement",
        "HTMLIFrameElement",
        "HTMLFrameElement",
        "HTMLObjectElement",
        "HTMLEmbedElement",
        "Element",
        "Node",
        "Event",
        "CustomEvent",
        "ShadowRoot",
        "CSSStyleSheet",
        "DOMParser",
        "XMLHttpRequest",
        "Image",
        "customElements",
        "getComputedStyle",
        "requestAnimationFrame",
        "navigator",
    ]) {
        if (win[name] === undefined) {
            continue;
        }
        savedGlobals.push({
            name,
            descriptor: Object.getOwnPropertyDescriptor(globalThis, name),
        });
        if (!Reflect.set(globals, name, win[name])) {
            Object.defineProperty(globalThis, name, {
                value: win[name],
                configurable: true,
                writable: true,
            });
        }
    }
}

/**
 * Put globalThis back the way it was, so that the globals this file installs
 * cannot change the behaviour of any other test file.
 */
function restoreDom(): void {
    for (const { name, descriptor } of savedGlobals.reverse()) {
        if (descriptor === undefined) {
            Reflect.deleteProperty(globalThis, name);
        } else {
            Object.defineProperty(globalThis, name, descriptor);
        }
    }
    savedGlobals.length = 0;
}

describe("isYoutubeFlashSource", function () {
    before(async function () {
        installDom();
        // The module localizes its own UI on import; keys with no bundled text
        // are expected here and would only add noise.
        const error = console.error;
        console.error = () => {};
        try {
            const module = await import("../src/internal/player/inner");
            isYoutubeFlashSource = module.isYoutubeFlashSource;
        } finally {
            console.error = error;
        }
    });

    after(function () {
        restoreDom();
    });

    describe("with a YouTube Flash source", function () {
        for (const url of [
            "https://www.youtube.com/v/VIDEOID",
            "http://www.youtube.com/v/VIDEOID&hl=en_US",
            "https://m.youtube.com/v/VIDEOID",
            "https://youtube.com/v/VIDEOID",
            "https://www.youtube-nocookie.com/v/VIDEOID",
            "https://www.youtube.com./v/VIDEOID",
            "https://youtu.be./v/VIDEOID",
            "//www.youtube.com/v/VIDEOID",
        ]) {
            it(`should accept '${url}'`, function () {
                assert.equal(isYoutubeFlashSource(url), true);
            });
        }
    });

    describe("with a host that only looks like YouTube", function () {
        for (const url of [
            "https://www.youtube.com.evil.example/v/VIDEOID",
            "https://youtube.com.attacker.example/v/VIDEOID",
            "https://notyoutu.be/v/VIDEOID",
            "https://evil-youtu.be/v/VIDEOID",
        ]) {
            it(`should reject '${url}'`, function () {
                assert.equal(isYoutubeFlashSource(url), false);
            });
        }
    });

    describe("with something that is not a YouTube Flash source", function () {
        for (const url of [
            null,
            "",
            "https://example.com/movie.swf",
            "https://example.com/v/VIDEOID",
            "https://www.youtube.com/watch?v=VIDEOID",
            "https://www.youtube.com/embed/VIDEOID",
            "/v/VIDEOID",
        ]) {
            it(`should reject '${String(url)}'`, function () {
                assert.equal(isYoutubeFlashSource(url), false);
            });
        }
    });
});
