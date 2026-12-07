import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.ListTag;
import com.mojang.nbt.NbtIo;
import com.mojang.nbt.Tag;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.PrintStream;
import java.lang.reflect.Field;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.zip.CRC32;
import java.util.zip.DeflaterOutputStream;
import java.util.zip.InflaterInputStream;
import net.minecraft.client.player.RemotePlayer;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntityIO;
import net.minecraft.world.entity.item.Boat;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.item.Minecart;
import net.minecraft.world.entity.monster.Creeper;
import net.minecraft.world.entity.monster.Zombie;
import net.minecraft.world.entity.projectile.Arrow;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.chunk.storage.McRegionChunkStorage;
import net.minecraft.world.level.chunk.storage.OldChunkStorage;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.storage.FileLevelStorage;
import net.minecraft.world.level.storage.LevelData;
import net.minecraft.world.level.storage.LevelStorage;
import net.minecraft.world.level.storage.MapSavedData;
import net.minecraft.world.level.storage.McRegionLevelStorage;
import net.minecraft.world.level.storage.McRegionLevelStorageSource;
import net.minecraft.world.level.storage.MemoryLevelStorage;
import net.minecraft.world.level.storage.RegionFile;
import net.minecraft.world.level.storage.RegionFiles;
import net.minecraft.world.level.storage.SavedDataStorage;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.ChestTileEntity;
import net.minecraft.world.level.tile.entity.DispenserTileEntity;
import net.minecraft.world.level.tile.entity.FurnaceTileEntity;
import net.minecraft.world.level.tile.entity.MobSpawnerTileEntity;
import net.minecraft.world.level.tile.entity.MusicTileEntity;
import net.minecraft.world.level.tile.entity.RecordPlayerTileEntity;
import net.minecraft.world.level.tile.entity.SignTileEntity;
import net.minecraft.world.level.tile.entity.TileEntity;
import util.ProgressListener;

/**
 * Reference worlds and data for pc-storage's WP10 tests (crates/storage/tests/), from the Java game's own classes on
 * JDK 25. Nothing here starts the game, a window or LWJGL: levels run headless.
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   CP=D:/Downoloads/MinecraftMod/minecraft/bin
 *   DATA=crates/storage/tests/data
 *
 * gen <dir>: writes two small worlds the Java game generates, seed 42, into <dir>:
 *   - <dir>/mcregion: McRegion, as b1.7.3 saves: the overworld's chunks -1..1, the Nether's chunks -1..1 (of which
 *     b1.7.3 saves the four populated ones), a player with an inventory in level.dat and in players/, block entities of every kind
 *     but the piston, entities of several kinds, a map (data/map_0.dat, data/idcounts.dat);
 *   - <dir>/alpha: the old format (FileLevelStorage, OldChunkStorage: one gzipped file per chunk), version 0, which
 *     b1.7.3 converts.
 *   rm -rf $DATA/worlds && "$JAVA" -cp $CP tools/java-ref/StorageRef.java gen $DATA/worlds
 *   (then delete the session.lock files: they hold the clock, and the tests make their own.)
 *
 * convert <alpha world> <scratch dir>: copies the alpha world into the scratch dir, converts it with
 *   McRegionLevelStorageSource.convertLevel, and prints the progress, the level.dat after, what is left on disk, and
 *   every converted chunk as its uncompressed NBT's CRC-32 and length.
 *   "$JAVA" -cp $CP tools/java-ref/StorageRef.java convert $DATA/worlds/alpha <scratch> > $DATA/convert_ref.txt.new
 *
 * dump <world dir>: what the Java game sees when it loads a world: level.dat through prepareLevel, the map and the
 *   id counts through SavedDataStorage, each player file, and every chunk of every region file through
 *   McRegionChunkStorage.load: the CRC-32 of its five arrays, TerrainPopulated, and each entity and block entity
 *   with its NBT as Java saves it again (CRC-32). The world is read through a copy, as RegionFile opens files for
 *   writing.
 *   "$JAVA" -cp $CP tools/java-ref/StorageRef.java dump $DATA/worlds/mcregion <scratch> > $DATA/java_dump_ref.txt.new
 *   "$JAVA" -cp $CP tools/java-ref/StorageRef.java dump <a world pc-storage wrote> <scratch>
 *
 * bench <saves root> <scratch dir>: chunk load and save throughput, single-threaded, over every chunk of every region
 *   file under the root, measured as pc-storage's java_saves test (every_chunk_round_trips_through_level_chunk)
 *   measures it: read is inflate, parse and OldChunkStorage.load with fixTiles; write is OldChunkStorage.save,
 *   NbtIo.write and deflate. Two passes, the second reported.
 *   "$JAVA" -Xmx2g -cp $CP tools/java-ref/StorageRef.java bench D:/Downoloads/MinecraftMod <scratch>
 *
 * ASCII only.
 */
public class StorageRef {
    static PrintStream out;

    static long crc(byte[] b) {
        CRC32 c = new CRC32();
        c.update(b);
        return c.getValue();
    }

    static byte[] bytes(CompoundTag tag) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        NbtIo.write(tag, new DataOutputStream(bos));
        return bos.toByteArray();
    }

    static String hex(long v) {
        return Long.toHexString(v);
    }

    static class Quiet implements ProgressListener {
        public void progressStartNoAbort(String s) {
        }

        public void progressStage(String s) {
        }

        public void progressStagePercentage(int i) {
        }
    }

    static class Recording implements ProgressListener {
        List<Integer> stages = new ArrayList<>();

        public void progressStartNoAbort(String s) {
        }

        public void progressStage(String s) {
        }

        public void progressStagePercentage(int i) {
            this.stages.add(i);
        }
    }

    static void copyTree(File from, File to) throws Exception {
        if (from.isDirectory()) {
            to.mkdirs();
            String[] names = from.list();
            Arrays.sort(names);
            for (String n : names) {
                copyTree(new File(from, n), new File(to, n));
            }
        } else {
            Files.copy(from.toPath(), to.toPath());
        }
    }

    static void deleteTree(File f) {
        if (f.isDirectory()) {
            for (File c : f.listFiles()) {
                deleteTree(c);
            }
        }
        f.delete();
    }

    // ---- gen ---------------------------------------------------------------------------------------------------

    static int surface(Level level, int x, int z) {
        return level.getHeightmap(x, z);
    }

    static void fill(Level level) {
        // Block entities of each kind, on the surface of chunk (0, 0).
        int[][] at = {{2, 2}, {4, 2}, {6, 2}, {8, 2}, {10, 2}, {12, 2}, {14, 2}};
        int y;
        y = surface(level, at[0][0], at[0][1]);
        level.setTile(at[0][0], y, at[0][1], Tile.chest.id);
        ChestTileEntity chest = (ChestTileEntity)level.getTileEntity(at[0][0], y, at[0][1]);
        chest.setItem(0, new ItemInstance(Item.emerald, 3));
        chest.setItem(5, new ItemInstance(Item.pickAxe_iron, 1, 17));
        chest.setItem(26, new ItemInstance(Tile.cloth, 64, 14));
        y = surface(level, at[1][0], at[1][1]);
        level.setTile(at[1][0], y, at[1][1], Tile.furnace.id);
        FurnaceTileEntity furnace = (FurnaceTileEntity)level.getTileEntity(at[1][0], y, at[1][1]);
        furnace.setItem(0, new ItemInstance(Item.ironIngot, 2));
        furnace.setItem(1, new ItemInstance(Item.coal, 7));
        y = surface(level, at[2][0], at[2][1]);
        level.setTileAndData(at[2][0], y, at[2][1], Tile.sign.id, 4);
        SignTileEntity sign = (SignTileEntity)level.getTileEntity(at[2][0], y, at[2][1]);
        sign.messages[0] = "PrimeCraft";
        sign.messages[1] = "\u041f\u0440\u0438\u0432\u0435\u0442";
        sign.messages[3] = "WP10";
        y = surface(level, at[3][0], at[3][1]);
        level.setTile(at[3][0], y, at[3][1], Tile.mobSpawner.id);
        ((MobSpawnerTileEntity)level.getTileEntity(at[3][0], y, at[3][1])).setEntityId("Skeleton");
        y = surface(level, at[4][0], at[4][1]);
        level.setTile(at[4][0], y, at[4][1], Tile.musicBlock.id);
        ((MusicTileEntity)level.getTileEntity(at[4][0], y, at[4][1])).note = 11;
        y = surface(level, at[5][0], at[5][1]);
        level.setTile(at[5][0], y, at[5][1], Tile.recordPlayer.id);
        ((RecordPlayerTileEntity)level.getTileEntity(at[5][0], y, at[5][1])).record = Item.record_02.id;
        y = surface(level, at[6][0], at[6][1]);
        level.setTileAndData(at[6][0], y, at[6][1], Tile.dispenser.id, 3);
        ((DispenserTileEntity)level.getTileEntity(at[6][0], y, at[6][1])).setItem(4, new ItemInstance(Item.arrow, 33));

        // Entities, in chunk (0, 0) and (-1, -1).
        y = surface(level, 3, 9);
        level.addEntity(new ItemEntity(level, 3.5, y + 0.5, 9.25, new ItemInstance(Item.bread, 5)));
        y = surface(level, 6, 9);
        Minecart cart = new Minecart(level, 6.5, y, 9.5, 1);
        cart.setItem(3, new ItemInstance(Item.apple, 2));
        level.addEntity(cart);
        y = surface(level, 9, 9);
        level.addEntity(new Boat(level, 9.5, y + 1.0, 9.5));
        y = surface(level, 12, 12);
        Arrow arrow = new Arrow(level);
        arrow.moveTo(12.5, y + 3.0, 12.5, 45.0F, -10.0F);
        level.addEntity(arrow);
        y = surface(level, -7, -7);
        Zombie zombie = new Zombie(level);
        zombie.moveTo(-6.5, y, -6.5, 90.0F, 0.0F);
        level.addEntity(zombie);
        Creeper creeper = new Creeper(level);
        creeper.moveTo(-3.5, y + 40.0, -3.5, 180.0F, 0.0F);
        level.addEntity(creeper);
    }

    static RemotePlayer player(Level level) {
        RemotePlayer player = new RemotePlayer(level, "Tester");
        int y = surface(level, 8, 8);
        player.moveTo(8.5, y + 1.62, 8.5, 33.0F, 12.0F);
        player.inventory.setItem(0, new ItemInstance(Item.pickAxe_iron, 1, 5));
        player.inventory.setItem(1, new ItemInstance(Tile.cloth, 10, 3));
        player.inventory.setItem(8, new ItemInstance(Item.map, 1, 0));
        return player;
    }

    static void genMcRegion(File dir) throws Exception {
        LevelStorage storage = new McRegionLevelStorageSource(dir).selectLevel("mcregion", true);
        Level level = new Level(storage, "WP10 McRegion", Dimension.getNew(0), 42L);
        level.getLevelData().setSpawn(8, 64, 8);
        level.setTime(123456L);
        level.getLevelData().setRaining(true);
        level.getLevelData().setRainTime(777);
        level.getLevelData().setThunderTime(4321);
        for (int x = -1; x <= 1; x++) {
            for (int z = -1; z <= 1; z++) {
                level.getChunk(x, z);
            }
        }
        fill(level);
        RemotePlayer player = player(level);
        level.addEntity(player);
        // A map, as crafting one makes it (idcounts.dat now, map_0.dat at the save). Not drawn: drawing reads 128
        // blocks round the player and would generate the chunks there.
        Item.map.getSavedData(new ItemInstance(Item.map, 1, 0), level);

        Level nether = new Level(level, Dimension.getNew(-1));
        nether.setTime(99L);
        // b1.7.3 saves a Nether chunk only once population has changed it.
        for (int x = -1; x <= 1; x++) {
            for (int z = -1; z <= 1; z++) {
                nether.getChunk(x, z);
            }
        }
        nether.save(true, new Quiet());
        level.save(true, new Quiet());
        // The server's PlayerIO: players/<name>.dat holds saveWithoutId, gzipped.
        CompoundTag playerTag = new CompoundTag();
        player.saveWithoutId(playerTag);
        NbtIo.writeCompressed(playerTag, new FileOutputStream(new File(dir, "mcregion/players/Tester.dat")));
        RegionFiles.closeAll();
    }

    static void genAlpha(File dir) throws Exception {
        LevelStorage storage = new FileLevelStorage(dir, "alpha", true);
        Level level = new Level(storage, "WP10 Alpha", Dimension.getNew(0), 42L);
        level.getLevelData().setSpawn(8, 64, 8);
        level.setTime(4000L);
        for (int x = -1; x <= 0; x++) {
            for (int z = -1; z <= 0; z++) {
                level.getChunk(x, z);
            }
        }
        Level nether = new Level(level, Dimension.getNew(-1));
        for (int x = -1; x <= 0; x++) {
            for (int z = -1; z <= 1; z++) {
                nether.getChunk(x, z);
            }
        }
        nether.save(true, new Quiet());
        level.save(true, new Quiet());
    }

    // ---- convert -----------------------------------------------------------------------------------------------

    static void listTree(File base, File f, List<String> out) {
        if (f.isDirectory()) {
            String[] names = f.list();
            Arrays.sort(names);
            for (String n : names) {
                listTree(base, new File(f, n), out);
            }
            if (names.length == 0 && !f.equals(base)) {
                out.add(base.toPath().relativize(f.toPath()).toString().replace('\\', '/') + "/");
            }
        } else {
            out.add(base.toPath().relativize(f.toPath()).toString().replace('\\', '/'));
        }
    }

    static void regionChunks(File regionDir, String label) throws Exception {
        String[] names = regionDir.list();
        if (names == null) {
            return;
        }
        Arrays.sort(names);
        for (String n : names) {
            if (!n.endsWith(".mcr")) {
                continue;
            }
            RegionFile rf = new RegionFile(new File(regionDir, n));
            for (int z = 0; z < 32; z++) {
                for (int x = 0; x < 32; x++) {
                    DataInputStream dis = rf.readChunk(x, z);
                    if (dis == null) {
                        continue;
                    }
                    byte[] raw = dis.readAllBytes();
                    out.println("chunk " + label + " " + n + " " + x + " " + z + " " + raw.length + " " + hex(crc(raw)));
                }
            }
            rf.close();
        }
    }

    static void convert(File alpha, File scratch) throws Exception {
        File base = new File(scratch, "convert");
        deleteTree(base);
        copyTree(alpha, new File(base, alpha.getName()));
        McRegionLevelStorageSource source = new McRegionLevelStorageSource(base);
        out.println("requires " + source.requiresConversion(alpha.getName()));
        Recording progress = new Recording();
        source.convertLevel(alpha.getName(), progress);
        StringBuilder sb = new StringBuilder("progress");
        for (int p : progress.stages) {
            sb.append(' ').append(p);
        }
        out.println(sb);
        LevelData d = source.getDataTagFor(alpha.getName());
        out.println("level " + d.getStorageVersion() + " " + d.getSeed() + " " + d.getTime() + " " + d.getLevelName());
        List<String> files = new ArrayList<>();
        File world = new File(base, alpha.getName());
        listTree(world, world, files);
        for (String f : files) {
            if (!f.equals("session.lock")) {
                out.println("file " + f);
            }
        }
        regionChunks(new File(world, "region"), "overworld");
        regionChunks(new File(world, "DIM-1/region"), "nether");
        RegionFiles.closeAll();
    }

    // ---- dump --------------------------------------------------------------------------------------------------

    static Level refLevel() {
        return new Level(new MemoryLevelStorage(), "ref", Dimension.getNew(0), 0L);
    }

    static void dumpChunk(String label, LevelChunk c) throws Exception {
        out.println("chunk " + label + " " + c.x + " " + c.z + " pop " + (c.terrainPopulated ? 1 : 0) + " blocks "
            + hex(crc(c.blocks)) + " data " + hex(crc(c.data.data)) + " sky " + hex(crc(c.skyLight.data)) + " block "
            + hex(crc(c.blockLight.data)) + " height " + hex(crc(c.heightmap)) + " had " + (c.lastSaveHadEntities ? 1 : 0));
        for (int i = 0; i < c.entityBlocks.length; i++) {
            for (Object o : c.entityBlocks[i]) {
                Entity e = (Entity)o;
                CompoundTag t = new CompoundTag();
                boolean saved = e.save(t);
                out.println("  entity " + i + " " + EntityIO.getEncodeId(e) + " " + e.x + " " + e.y + " " + e.z + " "
                    + (saved ? hex(crc(bytes(t))) : "-"));
            }
        }
        for (TileEntity te : c.tileEntities.values()) {
            CompoundTag t = new CompoundTag();
            te.save(t);
            out.println("  tile " + t.getString("id") + " " + te.x + " " + te.y + " " + te.z + " " + hex(crc(bytes(t))));
        }
    }

    static void dumpRegions(File regionDir, String label, Level level, File dimDir) throws Exception {
        String[] names = regionDir.list();
        if (names == null) {
            return;
        }
        Arrays.sort(names);
        McRegionChunkStorage storage = new McRegionChunkStorage(dimDir);
        for (String n : names) {
            if (!n.endsWith(".mcr")) {
                continue;
            }
            String[] parts = n.split("\\.");
            int rx = Integer.parseInt(parts[1]);
            int rz = Integer.parseInt(parts[2]);
            RegionFile rf = RegionFiles.get(dimDir, rx * 32, rz * 32);
            for (int z = 0; z < 32; z++) {
                for (int x = 0; x < 32; x++) {
                    if (!rf.hasChunk(x, z)) {
                        continue;
                    }
                    LevelChunk c = storage.load(level, rx * 32 + x, rz * 32 + z);
                    if (c == null) {
                        out.println("chunk " + label + " " + (rx * 32 + x) + " " + (rz * 32 + z) + " null");
                    } else {
                        dumpChunk(label, c);
                    }
                }
            }
        }
    }

    @SuppressWarnings("unchecked")
    static void dump(File world, File scratch) throws Exception {
        File copyBase = new File(scratch, "dump");
        deleteTree(copyBase);
        File copy = new File(copyBase, world.getName());
        copyTree(world, copy);
        LevelStorage storage = new McRegionLevelStorageSource(copyBase).selectLevel(world.getName(), false);
        LevelData d = storage.prepareLevel();
        out.println("level " + d.getSeed() + " " + d.getXSpawn() + " " + d.getYSpawn() + " " + d.getZSpawn() + " "
            + d.getTime() + " " + d.getSizeOnDisk() + " " + d.getDimension() + " " + d.getStorageVersion() + " "
            + d.getRainTime() + " " + d.isRaining() + " " + d.getThunderTime() + " " + d.isThundering() + " "
            + d.getLevelName());
        Level level = refLevel();
        if (d.getLoadedPlayerTag() != null) {
            RemotePlayer p = new RemotePlayer(level, "Tester");
            p.load(d.getLoadedPlayerTag());
            CompoundTag t = new CompoundTag();
            p.saveWithoutId(t);
            out.println("player level.dat " + p.x + " " + p.y + " " + p.z + " " + hex(crc(bytes(t))));
        }
        File players = new File(copy, "players");
        String[] names = players.list();
        if (names != null) {
            Arrays.sort(names);
            for (String n : names) {
                CompoundTag tag = NbtIo.readCompressed(new FileInputStream(new File(players, n)));
                RemotePlayer p = new RemotePlayer(level, n);
                p.load(tag);
                CompoundTag t = new CompoundTag();
                p.saveWithoutId(t);
                out.println("player " + n + " " + p.x + " " + p.y + " " + p.z + " " + hex(crc(bytes(t))));
            }
        }
        SavedDataStorage saved = new SavedDataStorage(storage);
        Field idCounts = SavedDataStorage.class.getDeclaredField("idCounts");
        idCounts.setAccessible(true);
        List<String> ids = new ArrayList<>(((Map<String, Short>)idCounts.get(saved)).keySet());
        Collections.sort(ids);
        for (String id : ids) {
            out.println("idcount " + id + " " + ((Map<String, Short>)idCounts.get(saved)).get(id));
        }
        MapSavedData map = (MapSavedData)saved.get(MapSavedData.class, "map_0");
        if (map != null) {
            CompoundTag t = new CompoundTag();
            map.save(t);
            out.println("map map_0 " + map.xCenter + " " + map.zCenter + " " + map.dimension + " " + map.scale + " "
                + hex(crc(map.colors)) + " " + hex(crc(bytes(t))));
        }
        dumpRegions(new File(copy, "region"), "overworld", level, copy);
        Level hell = new Level(new MemoryLevelStorage(), "ref", Dimension.getNew(-1), 0L);
        dumpRegions(new File(copy, "DIM-1/region"), "nether", hell, new File(copy, "DIM-1"));
        RegionFiles.closeAll();
    }

    // ---- bench -------------------------------------------------------------------------------------------------

    static void findRegions(File dir, List<File> out) {
        File[] files = dir.listFiles();
        if (files == null) {
            return;
        }
        Arrays.sort(files);
        for (File f : files) {
            if (f.isDirectory()) {
                findRegions(f, out);
            } else if (f.getName().endsWith(".mcr")) {
                out.add(f);
            }
        }
    }

    static void bench(File root, File scratch) throws Exception {
        List<File> files = new ArrayList<>();
        findRegions(root, files);
        // The raw chunks, read once into memory so that the timing is of the chunk code, not the disk.
        List<byte[]> raws = new ArrayList<>();
        scratch.mkdirs();
        File tmp = new File(scratch, "bench.mcr");
        for (File f : files) {
            tmp.delete();
            Files.copy(f.toPath(), tmp.toPath());
            RegionFile rf = new RegionFile(tmp);
            for (int z = 0; z < 32; z++) {
                for (int x = 0; x < 32; x++) {
                    DataInputStream dis = rf.readChunk(x, z);
                    if (dis == null) {
                        continue;
                    }
                    // Back to zlib, as the region file stores it, so that the read below inflates it.
                    byte[] nbt = dis.readAllBytes();
                    ByteArrayOutputStream bos = new ByteArrayOutputStream();
                    DeflaterOutputStream dos = new DeflaterOutputStream(bos);
                    dos.write(nbt);
                    dos.close();
                    raws.add(bos.toByteArray());
                }
            }
            rf.close();
        }
        tmp.delete();
        Level level = refLevel();
        for (int pass = 0; pass < 2; pass++) {
            long tRead = 0;
            long tWrite = 0;
            long sink = 0;
            int chunks = 0;
            for (byte[] raw : raws) {
                long t0 = System.nanoTime();
                CompoundTag tag = NbtIo.read(new DataInputStream(new InflaterInputStream(new ByteArrayInputStream(raw))));
                if (!tag.contains("Level") || !tag.getCompound("Level").contains("Blocks")) {
                    continue;
                }
                LevelChunk chunk = OldChunkStorage.load(level, tag.getCompound("Level"));
                chunk.fixTiles();
                long t1 = System.nanoTime();
                CompoundTag root2 = new CompoundTag();
                CompoundTag levelTag = new CompoundTag();
                root2.put("Level", levelTag);
                OldChunkStorage.save(chunk, level, levelTag);
                ByteArrayOutputStream bos = new ByteArrayOutputStream(8096);
                DataOutputStream dos = new DataOutputStream(new DeflaterOutputStream(bos));
                NbtIo.write(root2, dos);
                dos.close();
                long t2 = System.nanoTime();
                sink += bos.size();
                tRead += t1 - t0;
                tWrite += t2 - t1;
                chunks++;
            }
            out.println("pass " + pass + ": " + chunks + " chunks; load " + (chunks * 1e9 / tRead) + " chunks/s ("
                + (tRead / 1e3 / chunks) + " us each); save " + (chunks * 1e9 / tWrite) + " chunks/s ("
                + (tWrite / 1e3 / chunks) + " us each); " + sink + " bytes out");
        }
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(new FileOutputStream(java.io.FileDescriptor.out), true, "US-ASCII");
        // Level and the tiles print to System.out; keep that off the reference.
        System.setOut(System.err);
        // Tile's static block must run before Recipes' (Tile's registers the crafting stats, which read the recipes).
        Class.forName("net.minecraft.world.level.tile.Tile");
        switch (args[0]) {
            case "gen":
                File dir = new File(args[1]);
                dir.mkdirs();
                genMcRegion(dir);
                genAlpha(dir);
                break;
            case "convert":
                convert(new File(args[1]), new File(args[2]));
                break;
            case "dump":
                dump(new File(args[1]), new File(args[2]));
                break;
            case "bench":
                bench(new File(args[1]), new File(args[2]));
                break;
            default:
                throw new IllegalArgumentException(args[0]);
        }
    }
}
