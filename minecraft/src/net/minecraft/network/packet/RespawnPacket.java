package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class RespawnPacket extends Packet {
    public byte dimension;

    public RespawnPacket() {
    }

    public RespawnPacket(byte dimension) {
        this.dimension = dimension;
    }

    public void handle(PacketListener listener) {
        listener.handleRespawn(this);
    }

    public void read(DataInputStream dis) throws IOException {
        this.dimension = dis.readByte();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeByte(this.dimension);
    }

    public int getEstimatedSize() {
        return 1;
    }
}
