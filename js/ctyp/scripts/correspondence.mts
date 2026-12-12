/**
 * Gate for the `@corbet-labs/ctyp/correspondence` subpath: the npm counterpart of the crate's
 * `ctyp::correspondence` (all of cletter, unchanged). Checks that
 *   - the package manifest and the JSR manifest publish the subpath and carry the dependency,
 *   - the subpath resolves through the package export map,
 *   - it re-exports every export of `@corbet-labs/cletter` as the very same binding,
 *   - the names an application uses are present and give cletter's answers,
 *   - the root entry point stays free of the letter rules.
 * Exits non-zero with the first mismatch.
 *
 * Run from the package root (after `bun install`):
 *   bun ./scripts/correspondence.mts
 */
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as cletter from '@corbet-labs/cletter';
import * as correspondence from '../src/correspondence.ts';
import * as root from '../src/index.ts';

const PACKAGE_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');

function check(condition: boolean, what: string): void {
    if (!condition) {
        throw new Error(what);
    }
}

function checkEqual<T>(actual: T, expected: T, what: string): void {
    const a = JSON.stringify(actual);
    const e = JSON.stringify(expected);
    if (a !== e) {
        throw new Error(`${what}: ${a} vs ${e}`);
    }
}

const SUBPATH = './correspondence';
const CLETTER = '@corbet-labs/cletter';

// 1. Manifests.
const pkg = JSON.parse(readFileSync(join(PACKAGE_ROOT, 'package.json'), 'utf8')) as {
    name: string;
    dependencies?: Record<string, string>;
    exports: Record<string, string | { types?: string; default?: string }>;
};
const jsr = JSON.parse(readFileSync(join(PACKAGE_ROOT, 'jsr.json'), 'utf8')) as {
    exports: Record<string, string>;
    imports?: Record<string, string>;
};
const entry = pkg.exports[SUBPATH];
check(typeof entry === 'object' && entry !== null, `package.json exports has no ${SUBPATH}`);
const object = entry as { types?: string; default?: string };
checkEqual(object.default, './src/correspondence.ts', 'package.json export source');
checkEqual(object.types, './dist/correspondence.d.ts', 'package.json export types');
check(existsSync(join(PACKAGE_ROOT, 'src/correspondence.ts')), 'src/correspondence.ts is missing');
const range = pkg.dependencies?.[CLETTER];
check(typeof range === 'string' && range.length > 0, `package.json does not depend on ${CLETTER}`);
checkEqual(jsr.exports[SUBPATH], './src/correspondence.ts', 'jsr.json export');
checkEqual(jsr.imports?.[CLETTER], `npm:${CLETTER}@${range}`, 'jsr.json import of cletter');

// 2. The subpath resolves through the package's own export map.
const resolved = import.meta.resolve(`${pkg.name}/correspondence`);
checkEqual(
    resolve(fileURLToPath(resolved)),
    join(PACKAGE_ROOT, 'src/correspondence.ts'),
    'export map resolution',
);

// 3. Everything cletter exports, as the same binding.
const cletterNames = Object.keys(cletter).sort();
check(cletterNames.length > 0, 'cletter exports nothing');
checkEqual(Object.keys(correspondence).sort(), cletterNames, 'export names differ from cletter');
for (const name of cletterNames) {
    check(
        (correspondence as Record<string, unknown>)[name] === (cletter as Record<string, unknown>)[name],
        `${name} is not cletter's binding`,
    );
}

// 4. The names an application uses (CareerVector's `lib/domain`), with cletter 0.5 answers.
const USED = [
    'opening',
    'salutation',
    'subject',
    'closing',
    'orthographyReplacements',
    'availableLocales',
    'normalizeLanguage',
    'countryFromLocation',
    'resolveDocumentLocale',
    'resolveLocale',
    'applyOrtho',
] as const;
for (const name of USED) {
    check(typeof correspondence[name] === 'function', `${name} is not exported as a function`);
}
checkEqual(correspondence.closing('de-ch'), 'Freundliche Grüsse', 'closing de-ch');
checkEqual(correspondence.closing('en'), 'Yours sincerely,', 'closing en');
checkEqual(correspondence.opening('de-ch'), 'Sehr geehrte Damen und Herren', 'opening de-ch');
checkEqual(correspondence.opening('en', 'Ada'), 'Dear Sir or Madam,', 'opening en with a name');
checkEqual(correspondence.subject('en', 'Hello'), 'Application for Hello', 'subject en');
checkEqual(correspondence.salutation('de-ch', 'Frau Anna Muster'), 'Sehr geehrte Frau Muster', 'salutation de-ch');
checkEqual(correspondence.normalizeLanguage('de-CH'), 'de-ch', 'normalizeLanguage');
checkEqual(correspondence.countryFromLocation('Zürich, Zug'), 'CH', 'countryFromLocation');
checkEqual(
    correspondence.resolveDocumentLocale('en', 'Zürich'),
    { locale: 'en', date_locale: 'en-ch', region: 'CH' },
    'resolveDocumentLocale',
);
checkEqual(correspondence.resolveLocale('en', 'Zürich'), 'en', 'resolveLocale');
checkEqual(correspondence.applyOrtho('de-ch', 'Straße groß'), 'Strasse gross', 'applyOrtho');
checkEqual(correspondence.orthographyReplacements('de-ch').slice(0, 2), [['ß', 'ss'], ['ẞ', 'SS']], 'orthography');
check(correspondence.availableLocales().includes('de-ch'), 'availableLocales lacks de-ch');

// 5. The root entry point (the measurement adapter) does not carry the letter rules.
for (const name of USED) {
    check(!(name in root), `the root entry point exports ${name}`);
}

console.log(`correspondence: ${cletterNames.length} cletter exports re-exported unchanged, ${USED.length} used names pinned`);
