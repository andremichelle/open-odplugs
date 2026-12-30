// node hide.mjs <archive>... : marks every symbol of the wasm objects in an archive hidden. The C++ library is compiled with visible ones,
// which a side module would import and export by the thousand instead of calling them directly.
import {readFileSync, writeFileSync} from "node:fs"

const Hidden = 0x04, Local = 0x02, Undefined = 0x10, ExplicitName = 0x40

const hideObject = bytes => {
    let pos = 8
    const varint = () => {
        let result = 0, shift = 0, byte
        do {
            byte = bytes[pos++]
            result += (byte & 0x7f) * 2 ** shift
            shift += 7
        } while (byte & 0x80)
        return result
    }
    const skipName = () => {
        const length = varint()
        pos += length
    }
    while (pos < bytes.length) {
        const id = bytes[pos++], size = varint(), end = pos + size
        if (id === 0) {
            const length = varint(), name = Buffer.from(bytes.subarray(pos, pos + length)).toString()
            pos += length
            if (name === "linking") {
                varint()
                while (pos < end) {
                    const type = bytes[pos++], length = varint(), next = pos + length
                    if (type === 8) {
                        for (let count = varint(); count > 0; count--) {
                            const kind = bytes[pos++], at = pos, flags = varint()
                            if ((flags & Local) === 0) {bytes[at] |= Hidden}
                            if (kind === 1) {
                                skipName()
                                if ((flags & Undefined) === 0) {
                                    varint()
                                    varint()
                                    varint()
                                }
                            } else if (kind === 3) {
                                varint()
                            } else {
                                varint()
                                if ((flags & Undefined) === 0 || (flags & ExplicitName) !== 0) {skipName()}
                            }
                        }
                    }
                    pos = next
                }
            }
        }
        pos = end
    }
}

for (const file of process.argv.slice(2)) {
    const archive = readFileSync(file)
    for (let pos = 8; pos < archive.length;) {
        const size = Number(archive.subarray(pos + 48, pos + 58).toString())
        const member = archive.subarray(pos + 60, pos + 60 + size)
        if (member.readUInt32LE(0) === 0x6d736100) {hideObject(member)}
        pos += 60 + size + (size & 1)
    }
    writeFileSync(file, archive)
}
