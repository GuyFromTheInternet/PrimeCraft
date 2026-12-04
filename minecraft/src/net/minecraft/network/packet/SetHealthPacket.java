package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class SetHealthPacket extends Packet {
    public int health;

    public void read(DataInputStream dis) throws IOException {
        this.health = dis.readShort();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeShort(this.health);
    }

    public void handle(PacketListener listener) {
        listener.handleSetHealth(this);
    }

    public int getEstimatedSize() {
        return 2;
    }
}
