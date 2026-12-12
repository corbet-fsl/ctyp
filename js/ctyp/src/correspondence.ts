/**
 * Locale-correct business correspondence: all of `@corbet-labs/cletter` (and with it the cnice salutations
 * and closings, the cdate formats and the cink signature images), under one path.
 *
 * This is the npm counterpart of the crate's `ctyp::correspondence`: the output is `cletter`'s, unchanged,
 * and `@corbet-labs/ctyp` is the only package an application imports. It is a subpath on purpose: importing
 * `@corbet-labs/ctyp` alone (the measurement adapter) does not load the letter rules.
 *
 *     import { closing, opening, applyOrtho } from '@corbet-labs/ctyp/correspondence';
 */
export * from '@corbet-labs/cletter';
