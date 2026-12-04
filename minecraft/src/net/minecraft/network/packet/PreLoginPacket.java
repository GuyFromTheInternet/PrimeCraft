package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class PreLoginPacket extends Packet {
    public String userName;

    public PreLoginPacket() {
    }

    public PreLoginPacket(String userName) {
        this.userName = userName;
    }

    public void read(DataInputStream dis) throws IOException {
        this.userName = readString(dis, 32);
    }

    public void write(DataOutputStream dos) throws IOException {
        writeString(this.userName, dos);
    }

    public void handle(PacketListener listener) {
        listener.handlePreLogin(this);
    }

    public int getEstimatedSize() {
        return 4 + this.userName.length() + 4;
    }
}
