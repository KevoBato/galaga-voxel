package kbato.voxel;

/** What sets this game apart from the others that share these files. */
final class Game {
    /** Ways the touch stick can point. */
    static final int SIDEWAYS = 0, FOUR_WAYS = 1, ANY_WAY = 2;

    static final String ZIP = "galaga.zip";
    static final String NEEDS = "Galaga needs your own arcade ROMs (MAME set galaga, Namco rev. B).";
    static final String BUTTON = "FIRE";
    static final int STICK = SIDEWAYS;
    /** How far the stick goes. */
    static final int STICK_REACH = 32;
    static final int SAMPLE_RATE = 48000;

    private Game() {}
}
