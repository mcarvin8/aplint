/**
 * An anonymous script: PMD reads its top-level variables as fields, so this
 * comment belongs to LIMIT, not to run().
 */
static final Integer LIMIT = 5;

public static void run() { // expect: AL801
    System.debug(LIMIT);
}
