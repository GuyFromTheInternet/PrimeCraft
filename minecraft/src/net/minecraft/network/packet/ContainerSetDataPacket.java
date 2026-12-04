package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class ContainerSetDataPacket extends Packet {
    public int containerId;
    public int id;
    public int value;

    public void handle(PacketListener listener) {
        listener.handleContainerSetData(this);
    }

    public void read(DataInputStream dis) throws IOException {
        this.containerId = dis.readByte();
        this.id = dis.readShort();
        this.value = dis.readShort();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeByte(this.containerId);
        dos.writeShort(this.id);
        dos.writeShort(this.value);
    }

    public int getEstimatedSize() {
        return 5;
    }
}
