package net.minecraft.world.level.storage;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.FileFilter;
import java.io.FileInputStream;
import java.io.FilenameFilter;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.zip.GZIPInputStream;
import util.Mth;
import util.ProgressListener;

public class McRegionLevelStorageSource extends FileLevelStorageSource {
    public McRegionLevelStorageSource(File dir) {
        super(dir);
    }

    public String getName() {
        return "Scaevolus' McRegion";
    }

    public List getLevelList() {
        ArrayList nearChunks = new ArrayList();
        File[] listFiles = this.baseDir.listFiles();

        for (File file : listFiles) {
            if (file.isDirectory()) {
                String name = file.getName();
                LevelData levelData = this.getDataTagFor(name);
                if (levelData != null) {
                    boolean requiresConversion = levelData.getStorageVersion() != 19132;
                    String levelName = levelData.getLevelName();
                    if (levelName == null || Mth.isEmpty(levelName)) {
                        levelName = name;
                    }

                    nearChunks.add(new LevelSummary(name, levelName, levelData.getLastPlayed(), levelData.getSizeOnDisk(), requiresConversion));
                }
            }
        }

        return nearChunks;
    }

    public void clearAll() {
        RegionFiles.closeAll();
    }

    public LevelStorage selectLevel(String levelId, boolean createPlayerDir) {
        return new McRegionLevelStorage(this.baseDir, levelId, createPlayerDir);
    }

    public boolean requiresConversion(String levelId) {
        LevelData levelData = this.getDataTagFor(levelId);
        return levelData != null && levelData.getStorageVersion() == 0;
    }

    public boolean convertLevel(String levelId, ProgressListener progress) {
        progress.progressStagePercentage(0);
        ArrayList chunkFiles = new ArrayList();
        ArrayList folders = new ArrayList();
        ArrayList hellChunkFiles = new ArrayList();
        ArrayList hellFolders = new ArrayList();
        File file = new File(this.baseDir, levelId);
        File hellDir = new File(file, "DIM-1");
        System.out.println("Scanning folders...");
        this.findChunkFiles(file, chunkFiles, folders);
        if (hellDir.exists()) {
            this.findChunkFiles(hellDir, hellChunkFiles, hellFolders);
        }

        int total = chunkFiles.size() + hellChunkFiles.size() + folders.size() + hellFolders.size();
        System.out.println("Total conversion count is " + total);
        this.convertChunkFiles(file, chunkFiles, 0, total, progress);
        this.convertChunkFiles(hellDir, hellChunkFiles, chunkFiles.size(), total, progress);
        LevelData levelData = this.getDataTagFor(levelId);
        levelData.setStorageVersion(19132);
        LevelStorage levelStorage = this.selectLevel(levelId, false);
        levelStorage.saveLevelData(levelData);
        this.deleteFolders(folders, chunkFiles.size() + hellChunkFiles.size(), total, progress);
        if (hellDir.exists()) {
            this.deleteFolders(hellFolders, chunkFiles.size() + hellChunkFiles.size() + folders.size(), total, progress);
        }

        return true;
    }

    private void findChunkFiles(File dir, ArrayList<OldChunkFile> chunkFiles, ArrayList folders) {
        McRegionLevelStorageSource.FolderNameFilter folderNameFilter = new McRegionLevelStorageSource.FolderNameFilter();
        McRegionLevelStorageSource.ChunkNameFilter chunkNameFilter = new McRegionLevelStorageSource.ChunkNameFilter();
        File[] listFiles = dir.listFiles(folderNameFilter);

        for (File xFolder : listFiles) {
            folders.add(xFolder);
            File[] zFolders = xFolder.listFiles(folderNameFilter);

            for (File zFolder : zFolders) {
                File[] chunks = zFolder.listFiles(chunkNameFilter);

                for (File chunk : chunks) {
                    chunkFiles.add(new OldChunkFile(chunk));
                }
            }
        }
    }

    private void convertChunkFiles(File dir, ArrayList<OldChunkFile> chunkFiles, int progress, int total, ProgressListener progressListener) {
        Collections.sort(chunkFiles);
        byte[] buffer = new byte[4096];

        for (OldChunkFile oldChunkFile : chunkFiles) {
            int x = oldChunkFile.getX();
            int z = oldChunkFile.getZ();
            RegionFile regionFile = RegionFiles.get(dir, x, z);
            if (!regionFile.hasChunk(x & 31, z & 31)) {
                try {
                    DataInputStream dis = new DataInputStream(new GZIPInputStream(new FileInputStream(oldChunkFile.getFile())));
                    DataOutputStream dos = regionFile.getChunkOutput(x & 31, z & 31);
                    int read = 0;

                    while ((read = dis.read(buffer)) != -1) {
                        dos.write(buffer, 0, read);
                    }

                    dos.close();
                    dis.close();
                } catch (IOException e) {
                    e.printStackTrace();
                }
            }

            progress++;
            int round = (int)Math.round(100.0 * progress / total);
            progressListener.progressStagePercentage(round);
        }

        RegionFiles.closeAll();
    }

    private void deleteFolders(ArrayList<File> folders, int progress, int total, ProgressListener progressListener) {
        for (File folder : folders) {
            File[] files = folder.listFiles();
            deleteFiles(files);
            folder.delete();
            progress++;
            int round = (int)Math.round(100.0 * progress / total);
            progressListener.progressStagePercentage(round);
        }
    }

    static class ChunkNameFilter implements FilenameFilter {
        public static final Pattern PATTERN = Pattern.compile("c\\.(-?[0-9a-z]+)\\.(-?[0-9a-z]+)\\.dat");

        private ChunkNameFilter() {
        }

        public boolean accept(File dir, String name) {
            Matcher matcher = PATTERN.matcher(name);
            return matcher.matches();
        }
    }

    static class FolderNameFilter implements FileFilter {
        public static final Pattern PATTERN = Pattern.compile("[0-9a-z]|([0-9a-z][0-9a-z])");

        private FolderNameFilter() {
        }

        public boolean accept(File file) {
            if (file.isDirectory()) {
                Matcher matcher = PATTERN.matcher(file.getName());
                return matcher.matches();
            } else {
                return false;
            }
        }
    }
}
