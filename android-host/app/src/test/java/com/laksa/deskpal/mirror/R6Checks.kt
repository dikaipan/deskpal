package com.laksa.deskpal.mirror

/** Run with `gradlew :app:r6Checks`: Mirror geometry and text editing, no Android needed. */
fun main() {
    check(MirrorMapping.videoSize(1080, 2400) == (864 to 1920))
    check(MirrorMapping.videoSize(2400, 1080) == (1920 to 864))
    check(MirrorMapping.videoSize(720, 1280) == (720 to 1280))

    // Same shape: a plain scale.
    val straight = MirrorMapping.toScreen(432f, 960f, 864, 1920, 1080, 2400)
    check(straight.inside && straight.x == 540f && straight.y == 1200f) { "${straight.x},${straight.y}" }

    // Phone rotated to landscape inside the portrait video: bars above and below.
    val bar = MirrorMapping.toScreen(432f, 10f, 864, 1920, 2400, 1080)
    check(!bar.inside && bar.y == 0f)
    val middle = MirrorMapping.toScreen(432f, 960f, 864, 1920, 2400, 1080)
    check(middle.inside && kotlin.math.abs(middle.x - 1200f) < 1f && kotlin.math.abs(middle.y - 540f) < 1f)

    check(MirrorMapping.editText("halo", 4, 4, "!") == ("halo!" to 5))
    check(MirrorMapping.editText("halo", -1, -1, "", delete = -1) == ("hal" to 3))
    check(MirrorMapping.editText("halo", 0, 0, "", delete = -1) == ("halo" to 0))
    check(MirrorMapping.editText("halo", 0, 0, "", delete = 1) == ("alo" to 0))
    check(MirrorMapping.editText("halo", 3, 1, "i") == ("hio" to 2))
    check(MirrorMapping.editText("a😀", 3, 3, "", delete = -1) == ("a" to 1))

    // The laptop's Desktop / Mirror choice wins; without one the phone's own choice applies.
    check(!MirrorMapping.wantsMirror(0, chosenMirror = false) && MirrorMapping.wantsMirror(0, chosenMirror = true))
    check(!MirrorMapping.wantsMirror(4, chosenMirror = true))
    check(MirrorMapping.wantsMirror(8, chosenMirror = false))
    check(!MirrorMapping.wantsMirror(1 or 2 or 4, chosenMirror = true))
    println("R6 checks passed")
}
