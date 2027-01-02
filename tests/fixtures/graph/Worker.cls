public class Worker implements UsedContract {
    public void persist(Account row) { update row; }
    public void run() {}
    public static void save(Account row) { update row; }
    public static void lookup() { Schema.getGlobalDescribe(); }
}
