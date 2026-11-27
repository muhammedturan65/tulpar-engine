// Test262 ECMA-262 Annex B Compatibility Test
// Evaluates escape, unescape, and String.prototype.substr per Annex B.2

const str = "Hello World! @#$";
const encoded = escape(str);
if (encoded.indexOf("%20") === -1) {
    throw new Error("escape failed to encode spaces");
}

const decoded = unescape(encoded);
if (decoded !== str) {
    throw new Error("unescape failed to roundtrip");
}

const sub = "TulparEngine".substr(0, 6);
if (sub !== "Tulpar") {
    throw new Error("substr failed");
}
