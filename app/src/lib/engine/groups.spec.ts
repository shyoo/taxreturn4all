import { describe, expect, it } from 'vitest';
import { MockEngine } from './mock';

describe('repeat group engine contract in browser preview', () => {
	it('blocks a selected business and shifts document references when another business is removed', async () => {
		const engine = new MockEngine();
		await engine.addDocument({ kind: '1099-nec', data: { '1': '100.00' } });
		for (let i = 0; i < 2; i++) await engine.addGroupInstance({ group: 'us.schc' });
		await expect(engine.removeGroupInstance({ group: 'us.schc', index: 0 })).rejects.toThrow('Reassign');
		await engine.setFact({ id: 'us.1099-nec.0.schc', value: 2 });
		await engine.removeGroupInstance({ group: 'us.schc', index: 1 });
		const group = (await engine.getInterview({ section: 'income' })).groups[0];
		expect(group.instances[1].blocked_by).toEqual(['us.1099-nec.0.box1']);
		await engine.removeDocument({ doc_id: engine.getDocuments().find(d => d.kind === '1099-nec')!.id });
		await engine.removeGroupInstance({ group: 'us.schc', index: 1 });
		expect((await engine.getInterview({ section: 'income' })).groups[0].count).toBe(1);
	});
	it('handles zero/max, rejects inactive facts, and retains empty entries across save/open', async () => {
		const engine = new MockEngine();
		expect((await engine.getInterview({ section: 'credits' })).groups[0].count).toBe(0);
		await expect(engine.setFact({ id: 'us.edu.student.0.qee_paid_2025', value: '100' })).rejects.toThrow('Add');
		for (let i = 0; i < 5; i++) await engine.addGroupInstance({ group: 'us.edu.student' });
		await expect(engine.addGroupInstance({ group: 'us.edu.student' })).rejects.toThrow('limit');
		await engine.saveReturn({ path: 'synthetic-demo' });
		await engine.newReturn({ tax_year: 2025, states: [] });
		await engine.openReturn({ path: 'synthetic-demo' });
		const group = (await engine.getInterview({ section: 'credits' })).groups[0];
		expect(group.count).toBe(5);
		expect(group.can_add).toBe(false);
	});

	it('moves student identity and evidence together on middle removal, without restoring deleted answers via undo', async () => {
		const engine = new MockEngine();
		for (let i = 0; i < 3; i++) {
			await engine.addGroupInstance({ group: 'us.edu.student' });
			await engine.setFact({ id: `us.edu.student.${i}.qee_paid_2025`, value: '100.00' });
			await engine.setFact({ id: `id.edu.student.${i}.name`, value: `Synthetic student ${i}` });
		}
		await engine.setFact({ id: 'us.edu.student.2.tin_by_due_date_confirmed', value: false });
		await engine.removeGroupInstance({ group: 'us.edu.student', index: 1 });
		const group = (await engine.getInterview({ section: 'credits' })).groups[0];
		expect(group.instances).toHaveLength(2);
		expect(group.instances[1].questions.find(q => q.fact === 'id.edu.student.1.name')?.value).toBe('Synthetic student 2');
		expect(group.instances[1].questions.find(q => q.fact.endsWith('tin_by_due_date_confirmed'))?.value).toBe(false);
		expect(engine.canUndo()).toBe(false);
		await engine.addGroupInstance({ group: 'us.edu.student' });
		expect((await engine.getInterview({ section: 'credits' })).groups[0].instances[2].questions).toHaveLength(1);
	});

	it('keeps nested vehicles with their business and enforces the vehicle limit', async () => {
		const engine = new MockEngine();
		await expect(engine.addGroupInstance({ group: 'us.schc.0.vehicle' })).rejects.toThrow('inactive');
		for (let i = 0; i < 3; i++) await engine.addGroupInstance({ group: 'us.schc' });
		await engine.addGroupInstance({ group: 'us.schc.2.vehicle' });
		await engine.setFact({ id: 'us.schc.2.vehicle.0.miles_business', value: 321 });
		await expect(engine.addGroupInstance({ group: 'us.schc.2.vehicle' })).rejects.toThrow('limit');
		await engine.removeGroupInstance({ group: 'us.schc', index: 1 });
		const vehicle = (await engine.getInterview({ section: 'income' })).groups[0].instances[1].groups[0];
		expect(vehicle.group).toBe('us.schc.1.vehicle');
		expect(vehicle.instances[0].questions[0].value).toBe(321);
		await engine.removeGroupInstance({ group: vehicle.group, index: 0 });
		await engine.addGroupInstance({ group: vehicle.group });
		expect((await engine.getInterview({ section: 'income' })).groups[0].instances[1].groups[0].instances[0].questions[0].value).toBeNull();
	});

	it('renumbers nested vehicles and reassigned document pointers when business zero is removed', async () => {
		const engine = new MockEngine();
		for (let i = 0; i < 3; i++) await engine.addGroupInstance({ group: 'us.schc' });
		await engine.addGroupInstance({ group: 'us.schc.0.vehicle' });
		await engine.setFact({ id: 'us.schc.0.vehicle.0.miles_business', value: 150 });
		await engine.addGroupInstance({ group: 'us.schc.2.vehicle' });
		await engine.setFact({ id: 'us.schc.2.vehicle.0.miles_business', value: 350 });

		await engine.addDocument({ kind: '1099-k', data: { '1a': '1500.00' } });
		await engine.setFact({ id: 'us.1099-k.0.schc', value: 0 });
		await engine.addDocument({ kind: '1099-nec', data: { '1': '2500.00' } });
		await engine.setFact({ id: 'us.1099-nec.0.schc', value: 2 });

		await expect(engine.removeGroupInstance({ group: 'us.schc', index: 0 })).rejects.toThrow('Reassign');
		await expect(engine.removeGroupInstance({ group: 'us.schc', index: 2 })).rejects.toThrow('Reassign');

		await engine.removeGroupInstance({ group: 'us.schc', index: 1 });
		let income = await engine.getInterview({ section: 'income' });
		expect(income.groups[0].count).toBe(2);
		expect(income.groups[0].instances[1].groups[0].instances[0].questions[0].value).toBe(350);
		expect(income.groups[0].instances[1].blocked_by).toEqual(['us.1099-nec.0.box1']);

		await engine.setFact({ id: 'us.1099-k.0.schc', value: 1 });
		await engine.removeGroupInstance({ group: 'us.schc', index: 0 });
		income = await engine.getInterview({ section: 'income' });
		expect(income.groups[0].count).toBe(1);
		expect(income.groups[0].instances[0].groups[0].instances[0].questions[0].value).toBe(350);
		expect(income.groups[0].instances[0].blocked_by.sort()).toEqual(['us.1099-k.0.box1a', 'us.1099-nec.0.box1']);
	});

	it('enforces max 3 rental properties and cleans up/renumbers federal and CA facts on removal', async () => {
		const engine = new MockEngine();
		let income = await engine.getInterview({ section: 'income' });
		const rentalBefore = income.groups.find(g => g.group === 'us.rental.property')!;
		expect(rentalBefore.count).toBe(0);
		expect(rentalBefore.max).toBe(3);
		expect(rentalBefore.can_add).toBe(true);

		for (let i = 0; i < 3; i++) {
			await engine.addGroupInstance({ group: 'us.rental.property' });
			await engine.setFact({ id: `us.rental.property.${i}.address.street`, value: `${100 + i} Rental Way` });
			await engine.setFact({ id: `us.rental.property.${i}.l3`, value: `${(i + 1) * 10000}.00` });
			await engine.setFact({ id: `ca.rental.property.${i}.ca_depreciation_override`, value: `${(i + 1) * 1000}.00` });
			await engine.setFact({ id: `ca.ftb3885a.${i}.l6`, value: `${(i + 1) * 500}.00` });
		}
		await expect(engine.addGroupInstance({ group: 'us.rental.property' })).rejects.toThrow('limit');

		// Remove property 0: deletes 0's federal + CA facts and shifts 1->0, 2->1
		await engine.removeGroupInstance({ group: 'us.rental.property', index: 0 });
		income = await engine.getInterview({ section: 'income' });
		const rental = income.groups.find(g => g.group === 'us.rental.property')!;
		expect(rental.count).toBe(2);
		expect(rental.can_add).toBe(true);
		expect(rental.instances[0].questions.find(q => q.fact === 'us.rental.property.0.address.street')?.value).toBe('101 Rental Way');
		expect(rental.instances[0].questions.find(q => q.fact === 'us.rental.property.0.l3')?.value).toBe('20000.00');
		expect(rental.instances[0].questions.find(q => q.fact === 'ca.rental.property.0.ca_depreciation_override')?.value).toBe('2000.00');
		expect(rental.instances[1].questions.find(q => q.fact === 'us.rental.property.1.address.street')?.value).toBe('102 Rental Way');
		expect(rental.instances[1].questions.find(q => q.fact === 'ca.rental.property.1.ca_depreciation_override')?.value).toBe('3000.00');

		// Old index 2 answers were cleaned up when shifted down
		const reopenedIdx2 = await engine.addGroupInstance({ group: 'us.rental.property' });
		expect(reopenedIdx2.index).toBe(2);
		const rentalAfterReadd = (await engine.getInterview({ section: 'income' })).groups.find(g => g.group === 'us.rental.property')!;
		expect(rentalAfterReadd.instances[2].questions.every(q => q.value === null)).toBe(true);
	});

	it('preserves direct setFact backward compatibility for us.rental.property', async () => {
		const engine = new MockEngine();
		await engine.setFact({ id: 'us.rental.property.1.l3', value: '18000.00' });
		const rental = (await engine.getInterview({ section: 'income' })).groups.find(g => g.group === 'us.rental.property')!;
		expect(rental.count).toBe(2);
		expect(rental.instances[1].questions.find(q => q.fact === 'us.rental.property.1.l3')?.value).toBe('18000.00');
	});
});
