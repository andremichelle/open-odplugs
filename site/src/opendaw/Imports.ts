import {Optional} from "@opendaw/lib-std"

// .odplug files opened from disk, each at /imported/<n>. They live in memory, a reload forgets them.
export namespace Imports {
    const files: Array<File> = []

    export const add = (file: File): number => files.push(file) - 1
    export const get = (index: number): Optional<File> => files[index]
}
