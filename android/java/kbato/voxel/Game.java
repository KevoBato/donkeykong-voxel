package kbato.voxel;

/** What sets this game apart from the others that share these files. */
final class Game {
    /** Ways the touch stick can point. */
    static final int SIDEWAYS = 0, FOUR_WAYS = 1, ANY_WAY = 2;

    static final String ZIP = "dkong.zip";
    static final String NEEDS = "Donkey Kong needs your own arcade ROMs (MAME set dkong, US set 1).";
    static final String BUTTON = "JUMP";
    static final int STICK = FOUR_WAYS;
    /** How far the stick goes. */
    static final int STICK_REACH = 32;
    static final int SAMPLE_RATE = 48000;

    private Game() {}
}
