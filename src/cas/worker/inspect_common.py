# Shared backend-neutral helpers for the function Inspect worker payload.
# Prepended before both the SymPy worker and Sage worker chunks; helpers here
# must stay pure Python and never reference backend-specific symbols.


def _lc_inspect_fmt(value):
    if value is None:
        return "undefined"
    try:
        number = float(value)
        if number == 0.0:
            return "0"
        if number.is_integer() and abs(number) < 1e15:
            return str(int(number))
        return "%.10g" % number
    except Exception:
        return str(value)


def _lc_inspect_bounds(roots):
    bounds = [None]
    for root in sorted(roots):
        bounds.append(root)
    bounds.append(None)
    return bounds


def _lc_inspect_limit_kind_text(text):
    """Classify a backend limit value without guessing finite asymptotes.

    Returns one of ``finite``, ``infinite``, ``nonconvergent``, or
    ``unevaluated``. Only ``finite`` limits may become horizontal asymptotes.
    """
    raw = "" if text is None else str(text)
    lowered = raw.lower()
    compact = lowered.replace(" ", "")
    tokens = (
        lowered.replace("(", " ")
        .replace(")", " ")
        .replace(",", " ")
        .replace("[", " ")
        .replace("]", " ")
        .split()
    )
    if (
        "accum" in compact
        or "nonconvergent" in compact
        or "oscillat" in compact
        or any(
            token in ("ind", "indeterminate", "nan", "undefined", "undef", "?")
            for token in tokens
        )
    ):
        return "nonconvergent"
    if (
        "limit(" in compact
        or "integral(" in compact
        or "sum(" in compact
        or "product(" in compact
        or "piecewise(" in compact
        or "unevaluated" in compact
        or "indefinite" in compact
    ):
        return "unevaluated"
    if (
        "oo" in lowered
        or "infinity" in lowered
        or "inf" in lowered
        or "zoo" in lowered
        or "∞" in raw
    ):
        return "infinite"
    return "finite"


def _lc_inspect_classify_stationary(derivative_checks):
    """Classify a real stationary point from derivative checks.

    ``derivative_checks`` is an ordered sequence of ``(order, is_exact_zero,
    numeric_value_or_none)`` for orders 2 and above. The first non-zero
    derivative decides: even order gives a min/max by sign; odd order gives a
    stationary inflection. If all checked orders vanish, report an explicitly
    flat point rather than misclassifying it as higher-order.
    """
    for order, is_zero, numeric in sorted(derivative_checks, key=lambda item: item[0]):
        if is_zero:
            continue
        if numeric is None or numeric == 0.0:
            return "derivative sign undetermined (order %d)" % order
        if order % 2 == 0:
            return "local minimum" if numeric > 0 else "local maximum"
        return "stationary inflection"
    return "flat stationary point (checked derivatives vanish)"


def _lc_inspect_root_bracket(numeric, real_roots):
    """Return an approximate numeric bracket around a real root.

    This is an explicitly approximate bracket, not a certified exact isolating
    interval. It is narrowed using neighboring real roots when available.
    """
    if numeric is None:
        return None
    distances = [
        abs(numeric - other)
        for other in real_roots
        if other is not None and abs(numeric - other) > 1e-9
    ]
    base = max(1e-6, abs(numeric) * 1e-4)
    if distances:
        delta = min(base, 0.5 * min(distances))
    else:
        delta = max(base, 1e-4)
    return "[%s, %s]" % (_lc_inspect_fmt(numeric - delta), _lc_inspect_fmt(numeric + delta))


def _lc_inspect_sign_changes(evaluate, entries, real_roots):
    """Build sign-change notes around real roots using numeric side samples.

    ``entries`` is a sorted sequence of ``(numeric, label, multiplicity)``.
    ``evaluate`` maps a real float to a finite float or ``None``.
    """
    notes = []
    for numeric, label, multiplicity in entries:
        distances = [
            abs(numeric - other)
            for other in real_roots
            if other is not None and abs(numeric - other) > 1e-9
        ]
        delta = max(1e-5, abs(numeric) * 1e-4)
        if distances:
            delta = min(delta, 0.25 * min(distances))
        left = evaluate(numeric - delta)
        right = evaluate(numeric + delta)
        if left is None or right is None or left == 0.0 or right == 0.0:
            continue
        if (left > 0) != (right > 0):
            direction = "+ to -" if left > 0 else "- to +"
            suffix = ""
            if multiplicity is not None:
                suffix = " (multiplicity %d)" % multiplicity
            notes.append("sign change at %s: %s%s" % (label, direction, suffix))
        elif multiplicity is not None and multiplicity % 2 == 0:
            notes.append(
                "no sign change at %s: even multiplicity %d" % (label, multiplicity)
            )
    return notes
