trigger AL106_ok on Account (before insert, after update) {
    if (Trigger.isBefore) { new AccountHandler().beforeInsert(Trigger.new); }
    AccountHandler.run();
}
