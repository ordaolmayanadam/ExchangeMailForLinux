import test from "node:test";
import assert from "node:assert/strict";
import { strings } from "../package/contents/code/strings.mjs";

test("both languages have every text", () => {
    const tr = strings("Ocak"), en = strings("January");
    assert.notEqual(tr, en);
    assert.equal(strings("Januar"), en);
    assert.deepEqual(Object.keys(tr), Object.keys(en));
    for (const texts of [tr, en])
        for (const [key, value] of Object.entries(texts)) {
            assert.ok(value.length > 0, key);
            assert.equal(value.length > 0 && Array.isArray(value), Array.isArray(en[key]), key);
            if (Array.isArray(value)) assert.equal(value.length, en[key].length, key);
            else assert.equal(value.includes("%1"), en[key].includes("%1"), key);
        }
});
