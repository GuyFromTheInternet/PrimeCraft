package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class LevelNoticePacket extends Packet {
    public static final String[] messages = new String[]{"tile.bed.notValid", null, null};
    public int notice;

    public void read(DataInputStream dis) throws IOException {
        this.notice = dis.readByte();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeByte(this.notice);
    }

    public void handle(PacketListener listener) {
        listener.handleLevelNotice(this);
    }

    public int getEstimatedSize() {
        return 1;
    }
}
