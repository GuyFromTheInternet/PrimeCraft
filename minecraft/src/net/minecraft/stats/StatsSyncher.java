package net.minecraft.stats;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileReader;
import java.io.FileWriter;
import java.io.IOException;
import java.io.PrintWriter;
import java.util.Map;
import net.minecraft.client.User;

public class StatsSyncher {
    private volatile boolean busy = false;
    private volatile Map<Stat, Integer> received = null;
    private volatile Map<Stat, Integer> failed = null;
    private PlayerStats playerStats;
    private File unsentFile;
    private File statsFile;
    private File unsentTmpFile;
    private File statsTmpFile;
    private File unsentOldFile;
    private File statsOldFile;
    private User user;
    private int saveDelay = 0;
    private int sendDelay = 0;

    public StatsSyncher(User user, PlayerStats playerStats, File dir) {
        this.unsentFile = new File(dir, "stats_" + user.name.toLowerCase() + "_unsent.dat");
        this.statsFile = new File(dir, "stats_" + user.name.toLowerCase() + ".dat");
        this.unsentOldFile = new File(dir, "stats_" + user.name.toLowerCase() + "_unsent.old");
        this.statsOldFile = new File(dir, "stats_" + user.name.toLowerCase() + ".old");
        this.unsentTmpFile = new File(dir, "stats_" + user.name.toLowerCase() + "_unsent.tmp");
        this.statsTmpFile = new File(dir, "stats_" + user.name.toLowerCase() + ".tmp");
        if (!user.name.toLowerCase().equals(user.name)) {
            this.renameOldCase(dir, "stats_" + user.name + "_unsent.dat", this.unsentFile);
            this.renameOldCase(dir, "stats_" + user.name + ".dat", this.statsFile);
            this.renameOldCase(dir, "stats_" + user.name + "_unsent.old", this.unsentOldFile);
            this.renameOldCase(dir, "stats_" + user.name + ".old", this.statsOldFile);
            this.renameOldCase(dir, "stats_" + user.name + "_unsent.tmp", this.unsentTmpFile);
            this.renameOldCase(dir, "stats_" + user.name + ".tmp", this.statsTmpFile);
        }

        this.playerStats = playerStats;
        this.user = user;
        if (this.unsentFile.exists()) {
            playerStats.addAll(this.loadAny(this.unsentFile, this.unsentTmpFile, this.unsentOldFile));
        }

        this.getStats();
    }

    private void renameOldCase(File dir, String oldName, File file) {
        File oldFile = new File(dir, oldName);
        if (oldFile.exists() && !oldFile.isDirectory() && !file.exists()) {
            oldFile.renameTo(file);
        }
    }

    private Map<Stat, Integer> loadAny(File file, File tmp, File old) {
        if (file.exists()) {
            return this.load(file);
        } else if (old.exists()) {
            return this.load(old);
        } else {
            return tmp.exists() ? this.load(tmp) : null;
        }
    }

    private Map<Stat, Integer> load(File file) {
        BufferedReader br = null;

        try {
            br = new BufferedReader(new FileReader(file));
            String s = "";
            StringBuilder sb = new StringBuilder();

            while ((s = br.readLine()) != null) {
                sb.append(s);
            }

            return PlayerStats.parse(sb.toString());
        } catch (Exception e) {
            e.printStackTrace();
        } finally {
            if (br != null) {
                try {
                    br.close();
                } catch (Exception e) {
                    e.printStackTrace();
                }
            }
        }

        return null;
    }

    private void save(Map<Stat, Integer> map, File file, File tmp, File old) throws IOException {
        PrintWriter printWriter = new PrintWriter(new FileWriter(tmp, false));

        try {
            printWriter.print(PlayerStats.toJson(this.user.name, "local", map));
        } finally {
            printWriter.close();
        }

        if (old.exists()) {
            old.delete();
        }

        if (file.exists()) {
            file.renameTo(old);
        }

        tmp.renameTo(file);
    }

    public void getStats() {
        if (this.busy) {
            throw new IllegalStateException("Can't get stats from server while StatsSyncher is busy!");
        }

        this.saveDelay = 100;
        this.busy = true;
        (new Thread() {
                public void run() {
                    try {
                        if (StatsSyncher.this.received != null) {
                            StatsSyncher.this.save(
                                StatsSyncher.this.received, StatsSyncher.this.statsFile, StatsSyncher.this.statsTmpFile, StatsSyncher.this.statsOldFile
                            );
                        } else if (StatsSyncher.this.statsFile.exists()) {
                            StatsSyncher.this.received = StatsSyncher.this.loadAny(
                                StatsSyncher.this.statsFile, StatsSyncher.this.statsTmpFile, StatsSyncher.this.statsOldFile
                            );
                        }
                    } catch (Exception e) {
                        e.printStackTrace();
                    } finally {
                        StatsSyncher.this.busy = false;
                    }
                }
            })
            .start();
    }

    public void saveStats(final Map<Stat, Integer> map) {
        if (this.busy) {
            throw new IllegalStateException("Can't save stats while StatsSyncher is busy!");
        }

        this.saveDelay = 100;
        this.busy = true;
        (new Thread() {
            public void run() {
                try {
                    StatsSyncher.this.save(map, StatsSyncher.this.unsentFile, StatsSyncher.this.unsentTmpFile, StatsSyncher.this.unsentOldFile);
                } catch (Exception e) {
                    e.printStackTrace();
                } finally {
                    StatsSyncher.this.busy = false;
                }
            }
        }).start();
    }

    public void saveNow(Map<Stat, Integer> map) {
        int tries = 30;

        while (this.busy) {
            if (--tries <= 0) {
                break;
            }

            try {
                Thread.sleep(100L);
            } catch (InterruptedException e) {
                e.printStackTrace();
            }
        }

        this.busy = true;

        try {
            this.save(map, this.unsentFile, this.unsentTmpFile, this.unsentOldFile);
        } catch (Exception e) {
            e.printStackTrace();
        } finally {
            this.busy = false;
        }
    }

    public boolean canSave() {
        return this.saveDelay <= 0 && !this.busy && this.failed == null;
    }

    public void tick() {
        if (this.saveDelay > 0) {
            this.saveDelay--;
        }

        if (this.sendDelay > 0) {
            this.sendDelay--;
        }

        if (this.failed != null) {
            this.playerStats.addUnsent(this.failed);
            this.failed = null;
        }

        if (this.received != null) {
            this.playerStats.mergeTotals(this.received);
            this.received = null;
        }
    }
}
