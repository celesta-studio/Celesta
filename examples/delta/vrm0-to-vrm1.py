#!/usr/bin/env python3
"""Convert a VRM 0.x avatar (.vrm) to VRM 1.0, for the DELTA 0.12.0 film.

Celesta's vrm plugin opens VRM 1.0 only. This follows UniVRM's migration for
what the film needs: the half turn about Y (a 0.x avatar faces -Z, a 1.0
avatar +Z), meta, humanoid, expressions, look-at, first person, MToon, and
spring bones. Standard library only.

    python3 vrm0-to-vrm1.py in.vrm out.vrm

It expects what UniVRM exports: one binary buffer, float positions and
normals, no sparse accessors, no node matrices. The output is your own
converted copy of the avatar: the avatar's license still applies to it.
"""
import json
import struct
import sys

JSON_CHUNK = 0x4E4F534A
BIN_CHUNK = 0x004E4942

EXPRESSIONS = {
    'neutral': 'neutral', 'a': 'aa', 'i': 'ih', 'u': 'ou', 'e': 'ee', 'o': 'oh',
    'blink': 'blink', 'blink_l': 'blinkLeft', 'blink_r': 'blinkRight',
    'joy': 'happy', 'angry': 'angry', 'sorrow': 'sad', 'fun': 'relaxed',
    'lookup': 'lookUp', 'lookdown': 'lookDown', 'lookleft': 'lookLeft', 'lookright': 'lookRight',
}
THUMBS = {'ThumbProximal': 'ThumbMetacarpal', 'ThumbIntermediate': 'ThumbProximal'}


def read_glb(path):
    with open(path, 'rb') as f:
        data = f.read()
    magic, version, _ = struct.unpack_from('<4sII', data, 0)
    if magic != b'glTF' or version != 2:
        sys.exit(f'{path}: not a binary glTF 2.0 file')
    offset, doc, blob = 12, None, bytearray()
    while offset < len(data):
        length, kind = struct.unpack_from('<II', data, offset)
        chunk = data[offset + 8:offset + 8 + length]
        if kind == JSON_CHUNK:
            doc = json.loads(chunk)
        elif kind == BIN_CHUNK:
            blob = bytearray(chunk)
        offset += 8 + length
    return doc, blob


def write_glb(path, doc, blob):
    text = json.dumps(doc, ensure_ascii=False, separators=(',', ':')).encode('utf-8')
    text += b' ' * (-len(text) % 4)
    blob = bytes(blob) + b'\0' * (-len(blob) % 4)
    with open(path, 'wb') as f:
        f.write(struct.pack('<4sII', b'glTF', 2, 12 + 8 + len(text) + 8 + len(blob)))
        f.write(struct.pack('<II', len(text), JSON_CHUNK) + text)
        f.write(struct.pack('<II', len(blob), BIN_CHUNK) + blob)


def linear(c):
    """An sRGB channel as linear light."""
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def linear_rgb(color):
    return [linear(color[0]), linear(color[1]), linear(color[2])]


def turn(doc, blob):
    """Turn the whole scene half round about Y: (x, y, z) -> (-x, y, -z)."""
    accessors, views = doc['accessors'], doc['bufferViews']

    def span(index, width):
        accessor = accessors[index]
        if accessor['componentType'] != 5126 or 'sparse' in accessor:
            sys.exit(f'accessor {index}: only plain float accessors are supported')
        view = views[accessor['bufferView']]
        if view.get('byteStride') not in (None, width * 4):
            sys.exit(f'accessor {index}: interleaved buffer views are not supported')
        return view.get('byteOffset', 0) + accessor.get('byteOffset', 0), accessor['count']

    vectors, tangents, matrices = set(), set(), set()
    for mesh in doc.get('meshes', []):
        for primitive in mesh['primitives']:
            for name in ('POSITION', 'NORMAL'):
                if name in primitive['attributes']:
                    vectors.add(primitive['attributes'][name])
            if 'TANGENT' in primitive['attributes']:
                tangents.add(primitive['attributes']['TANGENT'])
            for target in primitive.get('targets', []):
                for name in ('POSITION', 'NORMAL', 'TANGENT'):
                    if name in target:
                        vectors.add(target[name])
    for skin in doc.get('skins', []):
        if 'inverseBindMatrices' in skin:
            matrices.add(skin['inverseBindMatrices'])

    for index in vectors | tangents:
        width = 4 if index in tangents else 3
        offset, count = span(index, width)
        values = list(struct.unpack_from(f'<{count * width}f', blob, offset))
        for i in range(0, len(values), width):
            values[i], values[i + 2] = -values[i], -values[i + 2]
        struct.pack_into(f'<{count * width}f', blob, offset, *values)
        accessor = accessors[index]
        if 'min' in accessor and 'max' in accessor:
            low, high = accessor['min'], accessor['max']
            for axis in (0, 2):
                low[axis], high[axis] = -high[axis], -low[axis]
    sign = (-1.0, 1.0, -1.0, 1.0)
    for index in matrices:
        offset, count = span(index, 16)
        values = list(struct.unpack_from(f'<{count * 16}f', blob, offset))
        for i in range(len(values)):
            values[i] *= sign[(i % 16) // 4] * sign[i % 4]
        struct.pack_into(f'<{count * 16}f', blob, offset, *values)
    for node in doc['nodes']:
        if 'matrix' in node:
            sys.exit('node matrices are not supported')
        if 'translation' in node:
            t = node['translation']
            node['translation'] = [-t[0], t[1], -t[2]]
        if 'rotation' in node:
            q = node['rotation']
            node['rotation'] = [-q[0], q[1], -q[2], q[3]]


def meta(old):
    out = {
        'name': old.get('title') or 'avatar',
        'version': old.get('version') or '',
        'authors': [old.get('author') or 'unknown'],
        'licenseUrl': 'https://vrm.dev/licenses/1.0/',
        'avatarPermission': {'OnlyAuthor': 'onlyAuthor', 'ExplicitlyLicensedPerson': 'onlySeparatelyLicensedPerson', 'Everyone': 'everyone'}
            .get(old.get('allowedUserName'), 'onlyAuthor'),
        'allowExcessivelyViolentUsage': old.get('violentUssageName') == 'Allow',
        'allowExcessivelySexualUsage': old.get('sexualUssageName') == 'Allow',
        'commercialUsage': 'personalProfit' if old.get('commercialUssageName') == 'Allow' else 'personalNonProfit',
        'allowPoliticalOrReligiousUsage': False,
        'allowAntisocialOrHateUsage': False,
        'creditNotation': 'required' if 'BY' in (old.get('licenseName') or '') else 'unnecessary',
        'allowRedistribution': False,
        'modification': 'prohibited',
    }
    if old.get('contactInformation'):
        out['contactInformation'] = old['contactInformation']
    if old.get('otherPermissionUrl'):
        out['otherLicenseUrl'] = old['otherPermissionUrl']
    return out


def humanoid(old):
    bones = {}
    for bone in old['humanBones']:
        name = bone['bone']
        for before, after in THUMBS.items():
            if name.endswith(before):
                name = name[:-len(before)] + after
                break
        bones[name] = {'node': bone['node']}
    return {'humanBones': bones}


def expressions(old, doc):
    node_of_mesh = {}
    for index, node in enumerate(doc['nodes']):
        if 'mesh' in node:
            node_of_mesh.setdefault(node['mesh'], index)
    preset, custom = {}, {}
    for group in old.get('blendShapeGroups', []):
        expression = {
            'isBinary': bool(group.get('isBinary')),
            'morphTargetBinds': [
                {'node': node_of_mesh[bind['mesh']], 'index': bind['index'], 'weight': max(0.0, min(1.0, bind['weight'] / 100))}
                for bind in group.get('binds', []) if bind['mesh'] in node_of_mesh
            ],
        }
        name = EXPRESSIONS.get((group.get('presetName') or '').lower())
        if name and name not in preset:
            preset[name] = expression
        else:
            custom[group.get('name') or f'custom{len(custom)}'] = expression
    return {'preset': preset, 'custom': custom}


def look_at(old):
    def range_map(key, fallback):
        curve = old.get(key) or {}
        return {'inputMaxValue': curve.get('xRange', 90), 'outputScale': curve.get('yRange', fallback)}
    offset = old.get('firstPersonBoneOffset') or {}
    return {
        # 0.x keeps this offset in Unity's axes: mirror X for glTF facing +Z.
        'offsetFromHeadBone': [-offset.get('x', 0), offset.get('y', 0), offset.get('z', 0)],
        'type': 'expression' if old.get('lookAtTypeName') == 'BlendShape' else 'bone',
        'rangeMapHorizontalInner': range_map('lookAtHorizontalInner', 10),
        'rangeMapHorizontalOuter': range_map('lookAtHorizontalOuter', 10),
        'rangeMapVerticalDown': range_map('lookAtVerticalDown', 10),
        'rangeMapVerticalUp': range_map('lookAtVerticalUp', 10),
    }


def first_person(old, doc):
    flags = {'Auto': 'auto', 'Both': 'both', 'ThirdPersonOnly': 'thirdPersonOnly', 'FirstPersonOnly': 'firstPersonOnly'}
    annotations = []
    for annotation in old.get('meshAnnotations', []):
        for index, node in enumerate(doc['nodes']):
            if node.get('mesh') == annotation['mesh']:
                annotations.append({'node': index, 'type': flags.get(annotation.get('firstPersonFlag'), 'auto')})
    return {'meshAnnotations': annotations}


def mtoon(material, props):
    """Add VRMC_materials_mtoon to a glTF material from 0.x MToon properties."""
    floats, vectors, textures = props.get('floatProperties', {}), props.get('vectorProperties', {}), props.get('textureProperties', {})
    extensions = material.setdefault('extensions', {})
    extensions.pop('KHR_materials_unlit', None)
    if props.get('shader') != 'VRM/MToon':
        return False

    blend = int(floats.get('_BlendMode', 0))
    material['alphaMode'] = ('OPAQUE', 'MASK', 'BLEND', 'BLEND')[blend] if 0 <= blend <= 3 else 'OPAQUE'
    if blend == 1:
        material['alphaCutoff'] = floats.get('_Cutoff', 0.5)
    else:
        material.pop('alphaCutoff', None)
    material['doubleSided'] = int(floats.get('_CullMode', 2)) == 0
    queue = int(props.get('renderQueue', -1))
    offset = 0
    if blend == 2 and queue >= 0:
        offset = max(-9, min(0, queue - 3000))
    elif blend == 3 and queue >= 0:
        offset = max(0, min(9, queue - 2501))

    # 0.x shades between shadeShift and lerp(1, shadeShift, shadeToony); 1.0 names the middle and the width.
    shift, toony = floats.get('_ShadeShift', 0.0), floats.get('_ShadeToony', 0.9)
    low, high = shift, 1 + (shift - 1) * toony
    out = {
        'specVersion': '1.0',
        'transparentWithZWrite': blend == 3,
        'renderQueueOffsetNumber': offset,
        'shadeColorFactor': linear_rgb(vectors.get('_ShadeColor', [1, 1, 1, 1])),
        'shadingShiftFactor': max(-1.0, min(1.0, -(low + high) / 2)),
        'shadingToonyFactor': max(0.0, min(1.0, (2 - (high - low)) / 2)),
        'giEqualizationFactor': max(0.0, min(1.0, 1 - floats.get('_IndirectLightIntensity', 0.1))),
        'parametricRimColorFactor': linear_rgb(vectors.get('_RimColor', [0, 0, 0, 1])),
        'parametricRimFresnelPowerFactor': floats.get('_RimFresnelPower', 1.0),
        'parametricRimLiftFactor': floats.get('_RimLift', 0.0),
        'rimLightingMixFactor': floats.get('_RimLightingMix', 0.0),
        'uvAnimationScrollXSpeedFactor': floats.get('_UvAnimScrollX', 0.0),
        'uvAnimationScrollYSpeedFactor': -floats.get('_UvAnimScrollY', 0.0),
        'uvAnimationRotationSpeedFactor': floats.get('_UvAnimRotation', 0.0),
    }
    for key, name in (('_ShadeTexture', 'shadeMultiplyTexture'), ('_RimTexture', 'rimMultiplyTexture'),
                      ('_SphereAdd', 'matcapTexture'), ('_OutlineWidthTexture', 'outlineWidthMultiplyTexture'),
                      ('_UvAnimMaskTexture', 'uvAnimationMaskTexture')):
        if key in textures:
            out[name] = {'index': textures[key]}
    out['matcapFactor'] = [1, 1, 1] if '_SphereAdd' in textures else [0, 0, 0]

    mode = int(floats.get('_OutlineWidthMode', 0))
    width = floats.get('_OutlineWidth', 0.0)
    if mode == 1:
        out['outlineWidthMode'] = 'worldCoordinates'
        out['outlineWidthFactor'] = width * 0.01
    elif mode == 2:
        out['outlineWidthMode'] = 'screenCoordinates'
        out['outlineWidthFactor'] = width * 0.01 * 0.5
    else:
        out['outlineWidthMode'] = 'none'
        out['outlineWidthFactor'] = 0.0
    out['outlineColorFactor'] = linear_rgb(vectors.get('_OutlineColor', [0, 0, 0, 1]))
    out['outlineLightingMixFactor'] = floats.get('_OutlineLightingMix', 1.0) if int(floats.get('_OutlineColorMode', 0)) == 1 else 0.0

    if '_EmissionColor' in vectors:
        material['emissiveFactor'] = [min(1.0, c) for c in linear_rgb(vectors['_EmissionColor'])]
    extensions['VRMC_materials_mtoon'] = out
    return True


def springs(old, doc):
    nodes = doc['nodes']
    colliders, groups, node_colliders = [], [], []
    for group in old.get('colliderGroups', []):
        indices = []
        for collider in group.get('colliders', []):
            offset = collider.get('offset') or {}
            indices.append(len(colliders))
            # 0.x keeps the offset in Unity's axes: mirror X for glTF facing +Z.
            colliders.append({'node': group['node'], 'shape': {'sphere': {
                'offset': [-offset.get('x', 0), offset.get('y', 0), offset.get('z', 0)], 'radius': collider.get('radius', 0)}}})
        groups.append({'name': nodes[group['node']].get('name', f'group{len(groups)}'), 'colliders': indices})
        node_colliders.append(group['node'])

    out = []
    for bones in old.get('boneGroups', []):
        if not bones.get('bones'):
            continue
        gravity = bones.get('gravityDir') or {}
        joint = {
            'hitRadius': bones.get('hitRadius', 0.02),
            'stiffness': bones.get('stiffiness', 1.0),
            'gravityPower': bones.get('gravityPower', 0.0),
            'gravityDir': [-gravity.get('x', 0), gravity.get('y', -1), gravity.get('z', 0)],
            'dragForce': bones.get('dragForce', 0.4),
        }

        def chains(node, chain):
            """Every root-to-leaf run of a root bone, one spring each; a branch starts a new spring at the fork."""
            chain = chain + [node]
            children = nodes[node].get('children', [])
            if not children:
                yield chain
                return
            yield from chains(children[0], chain)
            for child in children[1:]:
                yield from chains(child, [node])

        for root in bones['bones']:
            for chain in chains(root, []):
                if len(chain) < 2:
                    continue
                spring = {
                    'name': nodes[chain[0]].get('name', 'spring'),
                    'joints': [{'node': node, **joint} for node in chain],
                    'colliderGroups': [index for index in bones.get('colliderGroups', []) if 0 <= index < len(groups)],
                }
                if bones.get('center', -1) >= 0:
                    spring['center'] = bones['center']
                out.append(spring)
    return {'specVersion': '1.0', 'colliders': colliders, 'colliderGroups': groups, 'springs': out}


def convert(source, target):
    doc, blob = read_glb(source)
    old = (doc.get('extensions') or {}).get('VRM')
    if old is None:
        sys.exit(f'{source}: no VRM 0.x extension (is it already VRM 1.0?)')

    turn(doc, blob)
    vrm = {
        'specVersion': '1.0',
        'meta': meta(old.get('meta') or {}),
        'humanoid': humanoid(old['humanoid']),
        'expressions': expressions(old.get('blendShapeMaster') or {}, doc),
        'lookAt': look_at(old.get('firstPerson') or {}),
        'firstPerson': first_person(old.get('firstPerson') or {}, doc),
    }
    thumbnail = (old.get('meta') or {}).get('texture')
    if isinstance(thumbnail, int) and 0 <= thumbnail < len(doc.get('textures', [])):
        vrm['meta']['thumbnailImage'] = doc['textures'][thumbnail]['source']

    used = {'VRMC_vrm'}
    toon = False
    for material, props in zip(doc.get('materials', []), old.get('materialProperties', [])):
        toon = mtoon(material, props) or toon
        if not material.get('extensions'):
            material.pop('extensions', None)
    if toon:
        used.add('VRMC_materials_mtoon')
    doc['extensions'] = {'VRMC_vrm': vrm}
    spring = springs(old.get('secondaryAnimation') or {}, doc)
    if spring['springs']:
        doc['extensions']['VRMC_springBone'] = spring
        used.add('VRMC_springBone')
    kept = [name for name in doc.get('extensionsUsed', []) if name not in ('VRM', 'KHR_materials_unlit')]
    doc['extensionsUsed'] = sorted(set(kept) | used)
    doc.pop('extensionsRequired', None)
    doc['buffers'][0]['byteLength'] = len(blob)
    write_glb(target, doc, blob)
    print(f'{target}: VRM 1.0, {len(spring["springs"])} springs, {len(vrm["expressions"]["preset"])} preset expressions')


if __name__ == '__main__':
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    convert(sys.argv[1], sys.argv[2])
