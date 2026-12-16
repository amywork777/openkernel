"""Select frozen trial rows without regenerating numeric script literals."""
import hashlib
import json


def choose(seed, population, count):
    if not 0 < count < population:
        raise ValueError('proper nonempty subset required')
    bytes.fromhex(seed)
    ranked = sorted(range(population), key=lambda i: hashlib.sha256(
        (seed + ':' + str(i)).encode('ascii')).digest())
    return sorted(ranked[:count])


def select_array(script, name, indices, population):
    marker = 'const ' + name + ' = '
    if script.count(marker) != 1:
        raise ValueError('ambiguous script array')
    start = script.index(marker) + len(marker)
    decoder = json.JSONDecoder()
    values, end = decoder.raw_decode(script, start)
    if len(values) != population or indices != sorted(set(indices)) or any(
        i < 0 or i >= population for i in indices
    ):
        raise ValueError('invalid selection')
    cursor = start + 1
    chunks = []
    for _ in values:
        while script[cursor].isspace():
            cursor += 1
        _, stop = decoder.raw_decode(script, cursor)
        chunks.append(script[cursor:stop])
        cursor = stop
        while script[cursor].isspace():
            cursor += 1
        if script[cursor] == ',':
            cursor += 1
    return script[:start] + '[' + ','.join(chunks[i] for i in indices) + ']' + script[end:]


def script_subset(script, indices, population):
    for name in ('data', 'probes'):
        script = select_array(script, name, indices, population)
    return script
