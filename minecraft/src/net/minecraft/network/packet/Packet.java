package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;

public abstract class Packet {
    private static Map<Integer, Class<? extends Packet>> idToClassMap = new HashMap<>();
    private static Map<Class<? extends Packet>, Integer> classToIdMap = new HashMap<>();
    private static Set<Integer> receivedByClient = new HashSet<>();
    private static Set<Integer> receivedByServer = new HashSet<>();
    public final long createTime = System.currentTimeMillis();
    public boolean shouldDelay = false;
    private static HashMap<Integer, Packet.Counter> counters = new HashMap<>();
    private static int packetCount = 0;

    static void map(int id, boolean toClient, boolean toServer, Class clazz) {
        if (idToClassMap.containsKey(id)) {
            throw new IllegalArgumentException("Duplicate packet id:" + id);
        }

        if (classToIdMap.containsKey(clazz)) {
            throw new IllegalArgumentException("Duplicate packet class:" + clazz);
        }

        idToClassMap.put(id, clazz);
        classToIdMap.put(clazz, id);
        if (toClient) {
            receivedByClient.add(id);
        }

        if (toServer) {
            receivedByServer.add(id);
        }
    }

    public static Packet getPacket(int id) {
        try {
            Class e = idToClassMap.get(id);
            return e == null ? null : (Packet)e.newInstance();
        } catch (Exception e) {
            e.printStackTrace();
            System.out.println("Skipping packet with id " + id);
            return null;
        }
    }

    public final int getId() {
        return classToIdMap.get(this.getClass());
    }

    public static Packet readPacket(DataInputStream dis, boolean isServer) throws IOException {
        int id = 0;
        Packet packet = null;

        try {
            id = dis.read();
            if (id == -1) {
                return null;
            }

            if (isServer && !receivedByServer.contains(id) || !isServer && !receivedByClient.contains(id)) {
                throw new IOException("Bad packet id " + id);
            }

            packet = getPacket(id);
            if (packet == null) {
                throw new IOException("Bad packet id " + id);
            }

            packet.read(dis);
        } catch (EOFException e) {
            System.out.println("Reached end of stream");
            return null;
        }

        Packet.Counter counter = counters.get(id);
        if (counter == null) {
            counter = new Packet.Counter();
            counters.put(id, counter);
        }

        counter.add(packet.getEstimatedSize());
        packetCount++;
        if (packetCount % 1000 == 0) {
        }

        return packet;
    }

    public static void writePacket(Packet packet, DataOutputStream dos) throws IOException {
        dos.write(packet.getId());
        packet.write(dos);
    }

    public static void writeString(String str, DataOutputStream dos) throws IOException {
        if (str.length() > 32767) {
            throw new IOException("String too big");
        }

        dos.writeShort(str.length());
        dos.writeChars(str);
    }

    public static String readString(DataInputStream dis, int maxLength) throws IOException {
        short length = dis.readShort();
        if (length > maxLength) {
            throw new IOException("Received string length longer than maximum allowed (" + length + " > " + maxLength + ")");
        }

        if (length < 0) {
            throw new IOException("Received string length is less than zero! Weird string!");
        }

        StringBuilder sb = new StringBuilder();

        for (int i = 0; i < length; i++) {
            sb.append(dis.readChar());
        }

        return sb.toString();
    }

    public abstract void read(DataInputStream dis) throws IOException;

    public abstract void write(DataOutputStream dos) throws IOException;

    public abstract void handle(PacketListener listener);

    public abstract int getEstimatedSize();

    static {
        map(0, true, true, KeepAlivePacket.class);
        map(1, true, true, LoginPacket.class);
        map(2, true, true, PreLoginPacket.class);
        map(3, true, true, ChatPacket.class);
        map(4, true, false, SetTimePacket.class);
        map(5, true, false, SetEquippedItemPacket.class);
        map(6, true, false, SetSpawnPositionPacket.class);
        map(7, false, true, InteractPacket.class);
        map(8, true, false, SetHealthPacket.class);
        map(9, true, true, RespawnPacket.class);
        map(10, true, true, MovePlayerPacket.class);
        map(11, true, true, MovePlayerPacket.Pos.class);
        map(12, true, true, MovePlayerPacket.Rot.class);
        map(13, true, true, MovePlayerPacket.PosRot.class);
        map(14, false, true, PlayerActionPacket.class);
        map(15, false, true, UseItemPacket.class);
        map(16, false, true, SetCarriedItemPacket.class);
        map(17, true, false, UseBedPacket.class);
        map(18, true, true, AnimatePacket.class);
        map(19, false, true, PlayerCommandPacket.class);
        map(20, true, false, AddPlayerPacket.class);
        map(21, true, false, AddItemEntityPacket.class);
        map(22, true, false, TakeItemEntityPacket.class);
        map(23, true, false, AddEntityPacket.class);
        map(24, true, false, AddMobPacket.class);
        map(25, true, false, AddPaintingPacket.class);
        map(27, false, true, InputPacket.class);
        map(28, true, false, SetEntityMotionPacket.class);
        map(29, true, false, RemoveEntityPacket.class);
        map(30, true, false, MoveEntityPacket.class);
        map(31, true, false, MoveEntityPacket.Pos.class);
        map(32, true, false, MoveEntityPacket.Rot.class);
        map(33, true, false, MoveEntityPacket.PosRot.class);
        map(34, true, false, TeleportEntityPacket.class);
        map(38, true, false, EntityEventPacket.class);
        map(39, true, false, SetRidingPacket.class);
        map(40, true, false, SetEntityDataPacket.class);
        map(50, true, false, ChunkVisibilityPacket.class);
        map(51, true, false, BlockRegionUpdatePacket.class);
        map(52, true, false, ChunkTilesUpdatePacket.class);
        map(53, true, false, TileUpdatePacket.class);
        map(54, true, false, TileEventPacket.class);
        map(60, true, false, ExplodePacket.class);
        map(61, true, false, LevelEventPacket.class);
        map(70, true, false, LevelNoticePacket.class);
        map(71, true, false, AddLevelEntityPacket.class);
        map(100, true, false, ContainerOpenPacket.class);
        map(101, true, true, ContainerClosePacket.class);
        map(102, false, true, ContainerClickPacket.class);
        map(103, true, false, ContainerSetSlotPacket.class);
        map(104, true, false, ContainerSetContentPacket.class);
        map(105, true, false, ContainerSetDataPacket.class);
        map(106, true, true, ContainerAckPacket.class);
        map(130, true, true, SignUpdatePacket.class);
        map(131, true, false, ItemDataPacket.class);
        map(200, true, false, IncreaseStatPacket.class);
        map(255, true, true, DisconnectPacket.class);
    }

    static class Counter {
        private int count;
        private long size;

        private Counter() {
        }

        public void add(int bytes) {
            this.count++;
            this.size += bytes;
        }
    }
}
